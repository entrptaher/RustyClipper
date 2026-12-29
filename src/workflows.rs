use crate::{
    Input, State,
    handoff::{self, Stamp},
    job,
    policy::Recipe,
    queue::Phase,
    settings::Settings,
};
use rune::{FileDialogOptions, PopupItem, PopupMenu, Tx};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

#[derive(Clone, Deserialize, Serialize)]
pub struct Saved {
    path: PathBuf,
    stamp: Stamp,
    recipe: Recipe,
}

pub fn excluded(exclusions: &str) -> bool {
    if exclusions.trim().is_empty() {
        return false;
    }
    let Some(app) = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return true;
    };
    let id = app
        .bundleIdentifier()
        .map(|v| v.to_string())
        .unwrap_or_default();
    let name = app
        .localizedName()
        .map(|v| v.to_string())
        .unwrap_or_default();
    exclusions.split([',', ';']).map(str::trim).any(|item| {
        !item.is_empty() && (item.eq_ignore_ascii_case(&name) || item.eq_ignore_ascii_case(&id))
    })
}

pub fn notify_finished() {
    std::thread::spawn(|| {
        let _=Command::new("/usr/bin/osascript").args(["-e","display notification \"Queue finished. Review the tray before sharing.\" with title \"BloodyClipper\""]).status();
    });
}

impl State {
    pub fn start_workflows(&mut self) {
        if self.headless {
            return;
        }
        std::thread::spawn(|| {
            loop {
                handoff::cleanup();
                std::thread::sleep(std::time::Duration::from_secs(900));
            }
        });
        if self.settings.recover
            && let Ok(path) = Settings::file("pending.json")
            && let Ok(data) = fs::read(path)
        {
            self.recovering = serde_json::from_slice::<Vec<Saved>>(&data).unwrap_or_default();
            if !self.recovering.is_empty()
                && let Some(app) = &self.app
            {
                app.update(|s, tx| s.expand(true, tx));
            }
        }
        self.watch_folder();
    }

    pub fn checkpoint(&self) {
        if self.headless || !self.settings.recover {
            return;
        }
        let mut refs = self.recovering.clone();
        refs.extend(
            self.queue
                .items
                .iter()
                .filter(|r| r.pending() && r.source.from_drop)
                .filter_map(|r| {
                    Some(Saved {
                        path: r.source.path.clone(),
                        stamp: r.source.stamp?,
                        recipe: r.recipe.clone(),
                    })
                }),
        );
        let save = || -> io::Result<()> {
            let path = Settings::file("pending.json")?;
            fs::create_dir_all(path.parent().unwrap())?;
            let mut staging = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            serde_json::to_writer(&mut staging, &refs)?;
            staging.flush()?;
            staging.persist(path)?;
            Ok(())
        };
        if let Err(e) = save() {
            eprintln!("Checkpoint unavailable: {e}");
        }
    }

    pub fn recover(&mut self, accept: bool, tx: &mut Tx) {
        let mut skipped = 0;
        for item in std::mem::take(&mut self.recovering) {
            if accept
                && (item.stamp.check(&item.path).is_err()
                    || self
                        .queue
                        .enqueue(
                            vec![Input::Drop(item.path)],
                            None,
                            item.recipe,
                            true,
                            false,
                            false,
                        )
                        .is_err())
            {
                skipped += 1;
            }
        }
        self.expand(true, tx);
        if skipped > 0 {
            self.notify(format!("Skipped {skipped} changed or missing files"), tx);
        }
        self.pump();
    }

    pub fn select_all(&mut self) {
        let select = self.queue.items.iter().any(|r| !r.selected);
        for r in &mut self.queue.items {
            r.selected = select;
        }
        self.message = None;
    }

    pub fn toggle_row(&mut self, id: u64) {
        if let Some(row) = self.queue.row(id) {
            row.selected = !row.selected;
            self.focus = Some(id);
        }
        self.message = None;
    }

    pub fn restore(&mut self, tx: &mut Tx) {
        if self.queue.can_restore() {
            self.queue.restore();
            self.expand(true, tx);
        } else if let Some(id) = self.focus
            && let Some(row) = self.queue.row(id)
        {
            row.undo();
        }
    }

    pub fn preview(&mut self, tx: &mut Tx) {
        let id = self
            .focus
            .filter(|id| self.queue.items.iter().any(|i| i.id == *id))
            .or_else(|| self.queue.selected().next().map(|i| i.id));
        if let Some(id) = id {
            self.preview_file(id, tx);
        }
    }

    pub fn save_as(&mut self, tx: &mut Tx) {
        let id = self
            .focus
            .filter(|id| {
                self.queue
                    .items
                    .iter()
                    .any(|r| r.id == *id && r.output().is_some())
            })
            .or_else(|| self.queue.ready().next().map(|r| r.id));
        let Some(id) = id else {
            return;
        };
        let Some(out) = self.queue.row(id).and_then(|r| r.output()) else {
            return;
        };
        let file_name = out
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        tx.save_file(
            FileDialogOptions {
                title: "Save a copy".into(),
                file_name,
                ..Default::default()
            },
            move |s: &mut State, result, tx| {
                let Ok(Some(path)) = result else {
                    return;
                };
                let Some(output) = s.queue.row(id).and_then(|r| r.output()) else {
                    return;
                };
                let save = || -> io::Result<()> {
                    output.verify().map_err(io::Error::other)?;
                    let tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
                    fs::copy(&output.path, tmp.path())?;
                    output.verify().map_err(io::Error::other)?;
                    tmp.persist_noclobber(path)?;
                    Ok(())
                };
                let saved = save().is_ok();
                s.notify(
                    if saved {
                        "Saved a copy"
                    } else {
                        "Choose a new, writable filename"
                    },
                    tx,
                );
            },
        );
    }

    pub fn fit_selection(&mut self, tx: &mut Tx) {
        self.background_fit = false;
        match self.queue.fit(&self.settings.profile.limits) {
            Ok(0) => {
                if let Err(msg) = self
                    .queue
                    .check(&self.queue.ids(false), &self.settings.profile.limits)
                {
                    self.notify(msg, tx);
                } else {
                    self.notify("Selection fits", tx);
                }
            }
            Ok(_) => {
                self.message = None;
                self.pump();
            }
            Err(msg) => self.notify(msg, tx),
        }
    }

    pub fn preview_file(&mut self, id: u64, tx: &mut Tx) {
        let Some(row) = self.queue.row(id) else {
            return;
        };
        if row.source.verify().is_err()
            || row.output().is_some_and(|output| output.verify().is_err())
        {
            self.notify("File changed. Add it again.", tx);
            return;
        }
        if self.headless {
            return;
        }
        let view = crate::native::preview(&row.source.path, row.output().map(|o| o.path.as_path()));
        if view.is_none() {
            self.notify("Preview unavailable", tx);
            return;
        }
        self.preview_view = view;
        self.focus = Some(id);
        self.expand(true, tx);
    }

    pub fn row_menu(&mut self, id: u64, anchor: impl Into<rune::PopupAnchor>, tx: &mut Tx) {
        let Some(r) = self.queue.row(id) else {
            return;
        };
        self.focus = Some(id);
        let ready = r.output().is_some();
        let running = matches!(r.phase, Phase::Running(_));
        let menu = PopupMenu::new()
            .item(
                PopupItem::new("review", "Preview or compare")
                    .symbol("eye")
                    .enabled(ready),
            )
            .item(
                PopupItem::new("edit", "Compression settings…")
                    .enabled(!running)
                    .symbol("slider.horizontal.3"),
            )
            .item(PopupItem::new("retry", "Retry from original").enabled(!running))
            .item(PopupItem::new("undo", "Swap with previous result").enabled(r.can_undo()))
            .separator()
            .item(PopupItem::new("lock", "Lock size for fitting").checked(r.locked))
            .item(PopupItem::new("pin", "Keep when clearing").checked(r.pinned))
            .item(PopupItem::new("first", "Move to front").symbol("arrow.up.to.line"))
            .item(PopupItem::new("up", "Move up"))
            .item(PopupItem::new("down", "Move down"))
            .separator()
            .item(PopupItem::new("file", "Copy as file").enabled(ready))
            .item(PopupItem::new("save", "Save As…").enabled(ready))
            .item(PopupItem::new("finder", "Show in Finder").enabled(ready));
        tx.popup_menu(menu, anchor, move |s: &mut State, action, tx| {
            let Some(i) = s.queue.items.iter().position(|r| r.id == id) else {
                return;
            };
            let row = &mut s.queue.items[i];
            match action {
                Some("review") => s.preview_file(id, tx),
                Some("edit") => s.edit_file(id, tx),
                Some("retry") => {
                    row.retry(row.recipe.clone());
                    s.pump();
                }
                Some("undo") => row.undo(),
                Some("lock") => row.locked = !row.locked,
                Some("pin") => row.pinned = !row.pinned,
                Some("first") => {
                    let row = s.queue.items.remove(i);
                    s.queue.items.insert(0, row);
                }
                Some("up") if i > 0 => s.queue.items.swap(i, i - 1),
                Some("down") if i + 1 < s.queue.items.len() => s.queue.items.swap(i, i + 1),
                Some("file") => s.copy_ids(&[id], None, true, tx),
                Some("save") => s.save_as(tx),
                Some("finder") => {
                    if let Some(o) = s.queue.items[i].output() {
                        let _ = tx.reveal_path(&o.path);
                    }
                }
                _ => {}
            }
        });
    }

    pub fn batch_menu(&mut self, tx: &mut Tx) {
        let menu = PopupMenu::new()
            .item(PopupItem::new("all", "Select all / none"))
            .item(PopupItem::new("ready", "Select ready items only"))
            .item(PopupItem::new("undo", "Undo clear or remove").enabled(self.queue.can_restore()))
            .item(PopupItem::new("copy", "Copy selection as files"))
            .item(PopupItem::new("fit", "Fit selected files"))
            .item(PopupItem::new(
                "retry",
                "Apply current settings to selection",
            ))
            .item(
                PopupItem::new("pause", "Pause collection for 15 minutes")
                    .checked(self.clipboard_pause.is_some_and(|t| t > Instant::now())),
            )
            .item(PopupItem::new("limits", "Destinations and limits…"))
            .item(PopupItem::new("watch", "Automation and privacy…"));
        tx.popup_menu(menu, "batch", |s: &mut State, action, tx| match action {
            Some("all") => s.select_all(),
            Some("ready") => {
                for row in &mut s.queue.items {
                    row.selected = row.output().is_some();
                }
            }
            Some("undo") => s.restore(tx),
            Some("copy") => s.copy_ids(&s.queue.ids(false), None, true, tx),
            Some("fit") => s.fit_selection(tx),
            Some("retry") => {
                for row in &mut s.queue.items {
                    if row.selected && !row.locked {
                        row.retry(s.settings.recipe());
                    }
                }
                s.background_fit = true;
                s.pump();
            }
            Some("pause") => s.pause_collection(tx),
            Some("limits") => s.edit_page(crate::editor::Page::Limits, tx),
            Some("watch") => s.edit_page(crate::editor::Page::Automation, tx),
            _ => {}
        });
    }
}

pub fn notify_watcher_stop(token: &mut Option<Arc<AtomicBool>>) {
    if let Some(t) = token.take() {
        t.store(true, Ordering::Release);
    }
}

pub fn gather(files: &[PathBuf]) -> Result<Vec<Input>, &'static str> {
    fn visit(
        paths: &[PathBuf],
        result: &mut Vec<Input>,
        depth: usize,
        visited: &mut usize,
    ) -> Result<(), &'static str> {
        for path in paths {
            *visited += 1;
            if depth > 24 || *visited > 4096 {
                return Err("Choose a smaller folder.");
            }
            if depth > 0
                && (path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
                    || path.is_symlink())
            {
                continue;
            }
            if path.is_dir() {
                let mut entries = fs::read_dir(path)
                    .map_err(|_| "Can't read this folder.")?
                    .take(4097)
                    .map(|e| e.map(|f| f.path()))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| "Folder changed while reading.")?;
                entries.sort();
                visit(&entries, result, depth + 1, visited)?;
            } else if depth == 0 || job::EXTENSIONS.contains(&job::extension(path).as_str()) {
                if result.len() >= crate::clipboard::LIMIT {
                    return Err("Choose up to 64 files at once.");
                }
                result.push(Input::Drop(path.clone()));
            }
        }
        Ok(())
    }
    let mut inputs = Vec::new();
    visit(files, &mut inputs, 0, &mut 0)?;
    if inputs.is_empty() {
        return Err("No supported files in that folder.");
    }
    Ok(inputs)
}
