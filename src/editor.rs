//! Editable values stay local to one tray until the user saves.
use crate::{State, job, native, policy::Profile, queue::Phase, settings::Settings};
use rune::{FileDialogOptions, LoginItemStatus, PopupItem, PopupMenu, TextEdit, Tx};
use std::{collections::HashMap, fs, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Limits,
    Export,
    Automation,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Apply {
    Save,
    Waiting,
    Selection,
}

pub struct File {
    pub id: u64,
    pub name: String,
    pub ext: String,
    pub animated: bool,
}

pub struct Editor {
    pub page: Page,
    pub draft: Settings,
    pub fields: HashMap<&'static str, TextEdit>,
    pub file: Option<File>,
    pub login: bool,
    pub login_status: LoginItemStatus,
    waiting: Vec<u64>,
    selected: Vec<u64>,
}

fn registered(status: LoginItemStatus) -> bool {
    matches!(
        status,
        LoginItemStatus::Enabled | LoginItemStatus::RequiresApproval
    )
}

fn normalized_types(input: &str) -> Result<String, &'static str> {
    let mut types = Vec::new();
    for raw in input.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        if raw.is_empty() {
            continue;
        }
        let ext = raw.trim_matches('.');
        if ext.is_empty() || !ext.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Use extensions like jpg, png, mp4");
        }
        types.push(ext.to_ascii_lowercase());
    }
    Ok(types.join(","))
}

fn number(field: &TextEdit, max: f64) -> Option<f64> {
    let text = field.text.trim().replace(',', ".");
    if text.is_empty() {
        return Some(0.);
    }
    if !text.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| *n <= max)
}

fn whole(field: &TextEdit, max: usize) -> Option<usize> {
    number(field, max as f64)
        .filter(|n| n.fract() == 0.)
        .map(|n| n as usize)
}

fn divisor(binary: bool) -> f64 {
    if binary { 1048576. } else { 1_000_000. }
}

fn bytes(field: &TextEdit, binary: bool) -> Result<usize, &'static str> {
    let amount = number(field, 1_000_000.).ok_or("Check the size limit")? * divisor(binary);
    if amount > 0. && amount < 1. {
        return Err("Minimum size is one byte");
    }
    Ok((amount + 1e-7).floor() as usize)
}

fn numeric(value: f64) -> TextEdit {
    TextEdit::new(if value == 0. {
        String::new()
    } else {
        value.to_string()
    })
}

impl Editor {
    fn new(s: &State, page: Page, file: Option<File>) -> Self {
        let mut draft = s.settings.clone();
        let status = if s.headless || file.is_some() {
            LoginItemStatus::Disabled
        } else {
            rune::login_item_status()
        };
        if let Some(row) = file
            .as_ref()
            .and_then(|f| s.queue.items.iter().find(|r| r.id == f.id))
        {
            draft.profile.recipe = row.recipe.clone();
        } else {
            draft.profile.recipe.quality = draft.quality;
        }
        let fields = HashMap::from([
            ("replace", TextEdit::new(&draft.replace)),
            ("exclude", TextEdit::new(&draft.exclusions)),
            ("hours", numeric(draft.retain_hours as f64)),
        ]);
        let mut editor = Self {
            page,
            draft,
            fields,
            file,
            login: registered(status),
            login_status: status,
            waiting: s
                .queue
                .items
                .iter()
                .filter(|r| matches!(r.phase, Phase::Waiting))
                .map(|r| r.id)
                .collect(),
            selected: s.queue.ids(false),
        };
        editor.load_fields();
        editor
    }

    fn load_fields(&mut self) {
        let p = &self.draft.profile;
        let unit = divisor(p.limits.binary);
        self.fields.extend([
            (
                "name",
                TextEdit::new(if p.name == "Custom" { "" } else { &p.name }),
            ),
            ("total", numeric(p.limits.total as f64 / unit)),
            ("each", numeric(p.limits.per_file as f64 / unit)),
            ("reserve", numeric(p.limits.headroom as f64)),
            ("count", numeric(p.limits.max_files as f64)),
            ("formats", TextEdit::new(&p.limits.allowed)),
            ("edge", numeric(p.recipe.max_edge as f64)),
            ("target", numeric(p.recipe.target as f64 / unit)),
            ("start", numeric(p.recipe.start)),
            ("end", numeric(p.recipe.end)),
        ]);
    }

    fn profile(&self) -> Result<Profile, &'static str> {
        let mut profile = self.draft.profile.clone();
        let fields = &self.fields;
        let l = &mut profile.limits;
        let r = &mut profile.recipe;
        r.max_edge =
            whole(&fields["edge"], 32768).ok_or("Use a whole edge length up to 32,768 px")? as u32;
        if let Some(file) = &self.file {
            if job::MOVIES.contains(&file.ext.as_str()) && (1..640).contains(&r.max_edge) {
                return Err("Use at least 640 px for video");
            }
            r.target = bytes(&fields["target"], l.binary)?;
            r.start = number(&fields["start"], 864_000.).ok_or("Check the start time")?;
            r.end = number(&fields["end"], 864_000.).ok_or("Check the end time")?;
            if r.end > 0. && r.end <= r.start {
                return Err("End time must follow the start");
            }
        } else {
            profile.name = fields["name"].text.trim().to_owned();
            if profile.name.is_empty() {
                profile.name = "Custom".into();
            }
            l.total = bytes(&fields["total"], l.binary)?;
            l.per_file = bytes(&fields["each"], l.binary)?;
            l.max_files = whole(&fields["count"], 64).ok_or("Use a whole file count up to 64")?;
            l.headroom = whole(&fields["reserve"], 99).ok_or("Use 0–99% headroom")? as u8;
            l.allowed = normalized_types(&fields["formats"].text)?;
        }
        Ok(profile)
    }

    fn validated(&mut self) -> Result<Settings, &'static str> {
        let previous = self.page;
        self.page = if whole(&self.fields["edge"], 32768).is_none() {
            Page::Export
        } else {
            Page::Limits
        };
        let mut result = self.draft.clone();
        result.profile = self.profile()?;
        result.quality = result.profile.recipe.quality;
        self.page = Page::Automation;
        result.retain_hours = whole(&self.fields["hours"], 168)
            .filter(|&n| n > 0)
            .ok_or("Keep shared copies for 1–168 hours")? as u32;
        result.replace = normalized_types(&self.fields["replace"].text)?;
        result.exclusions = self.fields["exclude"]
            .text
            .split([',', ';'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        self.page = previous;
        Ok(result)
    }

    fn preset(&mut self, action: &str) -> Result<(), &'static str> {
        match action {
            "clear" => {
                for key in ["formats", "total", "each", "reserve", "count"] {
                    self.fields.insert(key, TextEdit::new(""));
                }
            }
            "save" => {
                let profile = self.profile()?;
                if profile.name == "Custom" {
                    return Err("Name the preset first");
                }
                self.draft.presets.retain(|p| p.name != profile.name);
                self.draft.presets.push(profile);
            }
            _ => {
                let Some((op, index)) = action.split_once('-') else {
                    return Ok(());
                };
                let Some(index) = index
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n < self.draft.presets.len())
                else {
                    return Ok(());
                };
                if op == "remove" {
                    self.draft.presets.remove(index);
                } else {
                    self.draft.profile = self.draft.presets[index].clone();
                    self.load_fields();
                }
            }
        }
        Ok(())
    }
}

impl State {
    pub fn edit_page(&mut self, page: Page, tx: &mut Tx) {
        if let Some(e) = &mut self.editor
            && e.file.is_none()
        {
            e.page = page;
        } else {
            self.editor = Some(Box::new(Editor::new(self, page, None)));
        }
        self.preview_view = None;
        self.message = None;
        self.expand(true, tx);
    }

    pub fn edit_file(&mut self, id: u64, tx: &mut Tx) {
        let Some(row) = self.queue.items.iter().find(|r| r.id == id) else {
            return;
        };
        if matches!(row.phase, Phase::Running(_)) {
            self.notify("File is still processing", tx);
            return;
        }
        if row.source.verify().is_err() {
            self.notify("Source changed. Add the file again.", tx);
            return;
        }
        let ext = job::extension(&row.source.path);
        let animated = matches!(ext.as_str(), "webp" | "gif") && native::animated(&row.source.path);
        let file = File {
            id,
            name: row.name.clone(),
            ext,
            animated,
        };
        self.focus = Some(id);
        self.editor = Some(Box::new(Editor::new(self, Page::Export, Some(file))));
        self.message = None;
        self.expand(true, tx);
    }

    pub fn folder(&mut self, watch: bool, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: if watch {
                "Watch folder"
            } else {
                "Save copies to"
            }
            .into(),
            ..Default::default()
        };
        tx.open_folder(options, move |s: &mut State, answer, tx| match answer {
            Ok(Some(path)) => s.set_folder(watch, path),
            Err(_) => s.notify("Couldn’t open folder picker", tx),
            _ => {}
        });
    }

    pub fn set_folder(&mut self, watch: bool, path: PathBuf) {
        if let Some(e) = &mut self.editor {
            if watch {
                e.draft.watch = path
            } else {
                e.draft.profile.recipe.folder = path
            }
        }
    }

    pub fn limit_menu(&mut self, tx: &mut Tx) {
        let caps = &self.settings.profile.limits;
        let shortcuts = |each: bool| {
            PopupMenu::new().items([("Chat", 10), ("Email", 20), ("Upload", 100)].map(
                |(name, mb)| {
                    let bytes = mb * 1_000_000;
                    let active = if each {
                        caps.total == 0 && caps.each() == bytes
                    } else {
                        caps.per_file == 0 && caps.combined() == bytes
                    };
                    let scope = if each { "each" } else { "total" };
                    PopupItem::new(format!("{scope}-{mb}"), format!("{name} · {mb} MB"))
                        .checked(active)
                },
            ))
        };
        let menu = PopupMenu::new()
            .item(PopupItem::new("none", "No limit").checked(caps.total == 0 && caps.per_file == 0))
            .separator()
            .submenu("Whole selection", shortcuts(false))
            .submenu("Each file", shortcuts(true))
            .item(PopupItem::new("custom", "Custom…"));
        tx.popup_menu(menu, "limits", |s: &mut State, choice, tx| {
            let Some(id) = choice else { return };
            if id == "custom" {
                s.edit_page(Page::Limits, tx);
                return;
            }
            let (total, each) = if id == "none" {
                (0, 0)
            } else {
                let Some((scope, value)) = id.split_once('-') else {
                    return;
                };
                let Some(mb) = value
                    .parse::<usize>()
                    .ok()
                    .filter(|v| matches!(v, 10 | 20 | 100))
                else {
                    return;
                };
                if scope == "each" {
                    (0, mb * 1_000_000)
                } else {
                    (mb * 1_000_000, 0)
                }
            };
            let old = s.settings.recipe();
            let profile = &mut s.settings.profile;
            profile.limits.total = total;
            profile.limits.per_file = each;
            profile.limits.headroom = 0;
            profile.limits.binary = false;
            profile.name = "Custom".into();
            let recipe = s.settings.recipe();
            s.queue.update_pending_limits(&old, &recipe);
            s.save_settings(tx);
            s.checkpoint();
        });
    }

    pub fn preset_menu(&mut self, tx: &mut Tx) {
        let Some(e) = self.editor.as_ref() else {
            return;
        };
        let mut menu = PopupMenu::new()
            .item(PopupItem::new("save", "Save or update preset"))
            .item(PopupItem::new("clear", "Clear limits"));
        if !e.draft.presets.is_empty() {
            menu = menu
                .separator()
                .items(
                    e.draft
                        .presets
                        .iter()
                        .enumerate()
                        .map(|(i, p)| PopupItem::new(format!("load-{i}"), &p.name)),
                )
                .separator()
                .submenu(
                    "Remove preset",
                    PopupMenu::new().items(
                        e.draft
                            .presets
                            .iter()
                            .enumerate()
                            .map(|(i, p)| PopupItem::new(format!("remove-{i}"), &p.name)),
                    ),
                );
        }
        tx.popup_menu(menu, "presets", |s: &mut State, choice, tx| {
            if let (Some(choice), Some(e)) = (choice, s.editor.as_mut()) {
                if let Err(err) = e.preset(choice) {
                    s.notify(err, tx)
                } else if choice == "save" {
                    s.notify("Preset ready. Save to keep it.", tx)
                }
            }
        });
    }

    pub fn save_editor(&mut self, how: Apply, tx: &mut Tx) {
        let Some(e) = self.editor.as_mut() else {
            return;
        };
        if let Some(file) = &e.file {
            let profile = match e.profile() {
                Ok(p) => p,
                Err(err) => {
                    self.notify(err, tx);
                    return;
                }
            };
            let Some(row) = self.queue.row(file.id) else {
                self.notify("File no longer in the tray", tx);
                return;
            };
            if matches!(row.phase, Phase::Running(_)) || row.source.verify().is_err() {
                self.notify("File is busy or changed", tx);
                return;
            }
            row.retry(profile.recipe);
            self.back(tx);
            self.pump();
            return;
        }
        if how == Apply::Selection && e.selected != self.queue.ids(false) {
            self.notify("Selection changed. Reopen limits.", tx);
            return;
        }
        let settings = match e.validated() {
            Ok(s) => s,
            Err(err) => {
                self.notify(err, tx);
                return;
            }
        };
        if e.login != registered(e.login_status) && !self.headless {
            match rune::set_login_item(e.login) {
                Ok(status) => e.login_status = status,
                Err(_) => {
                    e.page = Page::General;
                    self.notify("Move RustyClipper to Applications first", tx);
                    return;
                }
            }
        }
        if !self.headless && settings.save().is_err() {
            self.notify("Couldn’t save settings", tx);
            return;
        }
        let e = self.editor.take().unwrap();
        let old = std::mem::replace(&mut self.settings, settings);
        if self.settings.watch != old.watch {
            self.watch_folder();
        }
        if old.recover && !self.settings.recover {
            self.recovering.clear();
            if !self.headless
                && let Ok(path) = Settings::file("pending.json")
            {
                let _ = fs::remove_file(path);
            }
        }
        if old.collect != self.settings.collect {
            self.clipboard_pause = None;
            self.sync_collector();
        }
        if old.automatic != self.settings.automatic {
            self.queue.automatic(self.settings.automatic);
        }
        let recipe = self.settings.recipe();
        if how == Apply::Save && old.profile.limits != self.settings.profile.limits {
            self.queue.update_pending_limits(&old.recipe(), &recipe);
        }
        let mut pending = false;
        for row in &mut self.queue.items {
            if row.locked {
                continue;
            }
            match how {
                Apply::Selection if row.selected => {
                    if matches!(row.phase, Phase::Waiting) {
                        row.recipe = recipe.clone();
                    } else if !row.pending() && row.recipe != recipe {
                        row.retry(recipe.clone());
                    }
                    pending |= row.pending();
                }
                Apply::Waiting
                    if e.waiting.contains(&row.id) && matches!(row.phase, Phase::Waiting) =>
                {
                    row.recipe = recipe.clone()
                }
                Apply::Save
                    if old.quality != self.settings.quality
                        && row.selected
                        && matches!(row.phase, Phase::Waiting) =>
                {
                    row.recipe.quality = recipe.quality
                }
                _ => {}
            }
        }
        self.back(tx);
        if how == Apply::Selection {
            if pending {
                self.queue.release_batch();
                self.background_fit = true;
            } else {
                self.fit_selection(tx);
            }
        }
        if e.login && e.login_status == LoginItemStatus::RequiresApproval {
            self.notify("Approve RustyClipper in System Settings → Login Items", tx);
        } else if old.shortcut != self.settings.shortcut
            || old.dock_right != self.settings.dock_right
        {
            self.notify("Changes take effect on next launch", tx);
        }
        self.pump();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        Editor::new(
            &State {
                headless: true,
                ..Default::default()
            },
            Page::Limits,
            None,
        )
    }

    #[test]
    fn decimal_and_binary_budgets_round_trip_through_presets() {
        let mut e = editor();
        e.fields.insert("name", TextEdit::new("Mailbox"));
        e.fields.insert("each", TextEdit::new("1,25"));
        e.fields.insert("total", TextEdit::new("3.75"));
        e.fields.insert("formats", TextEdit::new(".JPG; png, PDF"));
        e.fields.insert("reserve", TextEdit::new("10"));
        let p = e.profile().unwrap();
        assert_eq!(p.limits.per_file, 1250000);
        assert_eq!(p.limits.combined(), 3375000);
        assert_eq!(p.limits.allowed, "jpg,png,pdf");
        e.draft.profile.limits.binary = true;
        e.preset("save").unwrap();
        e.preset("clear").unwrap();
        assert_eq!(e.profile().unwrap().limits.per_file, 0);
        e.preset("load-0").unwrap();
        let result = e.validated().unwrap();
        assert_eq!(result.profile, result.presets[0]);
        assert_eq!(result.profile.limits.per_file, 1310720);
        assert_eq!(result.profile.limits.total, 3932160);
        e.preset("remove-0").unwrap();
        assert!(e.draft.presets.is_empty());
    }

    #[test]
    fn invalid_input_points_to_the_right_section_and_preserves_other_edits() {
        let mut e = editor();
        for (field, bad, page) in [
            ("edge", "32769", Page::Export),
            ("total", "NaN", Page::Limits),
            ("count", "3.4", Page::Limits),
            ("hours", "0", Page::Automation),
            ("replace", "image/*", Page::Automation),
        ] {
            let old = e.fields.insert(field, TextEdit::new(bad)).unwrap();
            assert!(e.validated().is_err());
            assert_eq!(e.page, page);
            e.fields.insert(field, old);
        }
        assert!(e.validated().is_ok());
    }

    #[test]
    fn file_recipe_preserves_trim_rules() {
        let mut e = editor();
        e.file = Some(File {
            id: 1,
            name: "movie.mov".into(),
            ext: "mov".into(),
            animated: false,
        });
        e.fields.insert("edge", TextEdit::new("480"));
        assert!(e.profile().is_err());
        e.fields.insert("edge", TextEdit::new("1080"));
        e.fields.insert("start", TextEdit::new("11"));
        e.fields.insert("end", TextEdit::new("10"));
        assert!(e.profile().is_err());
        e.fields.insert("end", TextEdit::new("12.25"));
        assert_eq!(e.profile().unwrap().recipe.end, 12.25);
    }
}
