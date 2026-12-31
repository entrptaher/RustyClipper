mod cli;
mod clipboard;
mod drop_motion;
mod editor;
mod engine;
mod handoff;
mod job;
mod liquid;
mod mcp;
mod native;
mod panel;
mod policy;
mod queue;
mod settings;
mod visibility;
mod watch;
mod workflows;

use job::Input;
use queue::{Item, Queue};
use rune::{App, AppHandle, AppSpec, FileDialogOptions, Key, KeyEvent, Tx, WindowOptions};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Default)]
struct State {
    app: Option<AppHandle<Self>>,
    window: Option<rune::WindowHandle>,
    grab: Option<drop_motion::Grab>,
    queue: Queue,
    expanded: bool,
    visibility: visibility::Visibility,
    requested_size: Option<(f32, f32)>,
    hovering: bool,
    collector: Option<rune::clipboard::ClipboardSubscription>,
    last_revision: Option<isize>,
    message: Option<(String, Instant)>,
    settings: settings::Settings,
    editor: Option<Box<editor::Editor>>,
    preview_view: Option<rune::NativeView>,
    buttons: Option<rune::NativeView>,
    headless: bool,
    liquid: liquid::Liquid,
    zone: liquid::DropZone,
    carry: Vec<u64>,
    focus: Option<u64>,
    clipboard_pause: Option<Instant>,
    background_fit: bool,
    recovering: Vec<workflows::Saved>,
    last_progress: u8,
    exported: Vec<u64>,
    watch_token: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl State {
    fn expand(&mut self, expanded: bool, tx: &mut Tx) {
        if self.expanded != expanded {
            self.grab = None;
            self.visibility.over_drop = false;
            // Collapse already settles the bead before the viewport shrinks.
            if expanded {
                self.liquid.kick(0.6);
            }
        }
        self.expanded = expanded;
        if !expanded {
            // Release media playback, but keep unsaved settings on minimize.
            self.preview_view = None;
        }
        self.hovering = false;
        let size = if expanded {
            panel::size(self)
        } else {
            panel::DROP_SIZE
        };
        if self.requested_size != Some(size) {
            self.requested_size = Some(size);
            if expanded {
                tx.resize_window(size);
            } else {
                tx.resize_window_instant(size);
            }
        }
    }

    fn notify(&mut self, msg: impl Into<String>, tx: &mut Tx) {
        let duration = Duration::from_secs(3);
        self.message = Some((msg.into(), Instant::now() + duration));
        tx.wake_after(duration);
    }

    fn pump(&mut self) {
        let Some(app) = self.app.clone() else {
            return;
        };
        while let Some((id, source, cancel)) = self.queue.start_next() {
            let mut options = self.queue.row(id).unwrap().recipe.clone();
            // No single video can exceed the entire budget. Pass the ceiling
            // early so an impossible request needn't encode a full movie first.
            options.prepare_video_target(&source.path);
            let app = app.clone();
            std::thread::spawn(move || {
                let result = job::run(&source, &cancel, &options);
                app.update(move |state, tx| {
                    if cancel.stopped() {
                        return;
                    }
                    state.liquid.kick(1.);
                    let revision = state.queue.finish(id, result);
                    let complete = match state.queue.settle(id) {
                        Ok(done) => done,
                        Err(msg) => {
                            state.notify(msg, tx);
                            false
                        }
                    };
                    if complete
                        && let Some(rev) = revision
                        && let Some(row) = state.queue.items.iter().find(|r| r.id == id)
                    {
                        let batch = row.batch;
                        let auto = row.automatic_return;
                        if (auto
                            && state.settings.collect
                            && !state.settings.replace.is_empty()
                            && !state.clipboard_pause.is_some_and(|t| t > Instant::now()))
                            || (!auto && state.settings.copy_back)
                        {
                            let ids = state
                                .queue
                                .items
                                .iter()
                                .filter(|r| r.batch == batch)
                                .map(|r| r.id)
                                .collect::<Vec<_>>();
                            state.copy_ids(&ids, Some(rev), false, tx);
                        }
                    }
                    if !state.queue.running()
                        && !state.queue.selected().any(Item::pending)
                        && state.background_fit
                    {
                        state.background_fit = false;
                        if let Err(msg) = state.queue.fit(&state.settings.profile.limits) {
                            state.notify(msg, tx);
                        }
                    }
                    state.pump();
                    if !state.queue.running() && state.settings.notify && !state.headless {
                        workflows::notify_finished();
                    }
                });
            });
        }
        self.checkpoint();
    }

    fn add(&mut self, inputs: Vec<Input>, auto: Option<isize>, background: bool, tx: &mut Tx) {
        self.message = None;
        if !background {
            self.preview_view = None;
        }
        self.liquid.kick(1.);
        if let Err(e) = self.queue.enqueue(
            inputs,
            auto,
            self.settings.recipe(),
            background,
            background,
            false,
        ) {
            if background {
                self.stop_collecting(tx);
            }
            self.notify(e, tx);
        } else if !background {
            self.focus = self.queue.items.last().map(|r| r.id);
            self.background_fit = true;
        }
        if !background || self.expanded {
            self.expand(true, tx);
        }
        self.pump();
    }

    fn drop_files(&mut self, files: &[PathBuf], tx: &mut Tx) {
        self.visibility.stop_exit();
        let inputs = match workflows::gather(files) {
            Ok(v) => v,
            Err(msg) => {
                self.expand(true, tx);
                self.notify(msg, tx);
                return;
            }
        };
        self.add(inputs, None, false, tx);
    }

    fn save_settings(&mut self, tx: &mut Tx) {
        if !self.headless && self.settings.save().is_err() {
            self.notify("Couldn't save settings", tx);
        }
    }

    fn clear_detail(&mut self) {
        self.editor = None;
        self.preview_view = None;
    }

    fn back(&mut self, tx: &mut Tx) {
        self.clear_detail();
        self.message = None;
        self.expand(true, tx);
    }

    fn toggle_settings(&mut self, tx: &mut Tx) {
        if !self.expanded && self.editor.is_some() {
            self.expand(true, tx);
        } else if self.editor.is_some() {
            self.back(tx);
        } else {
            self.edit_page(editor::Page::General, tx);
        }
    }

    fn choose_quality(&mut self, quality: settings::Quality, tx: &mut Tx) {
        self.settings.quality = quality;
        self.settings.profile.recipe.quality = quality;
        // Preserve per-file locks, finished results and jobs already encoding.
        for row in &mut self.queue.items {
            if row.selected
                && !row.locked
                && matches!(row.phase, queue::Phase::Waiting | queue::Phase::Failed(_))
            {
                row.recipe.quality = quality;
            }
        }
        self.save_settings(tx);
        self.checkpoint();
    }

    fn quality_menu(&mut self, tx: &mut Tx) {
        let menu = rune::PopupMenu::picker(
            settings::Quality::ALL.map(|q| (q.argument(), q.label())),
            self.editor
                .as_ref()
                .map_or(self.settings.quality, |e| e.draft.profile.recipe.quality)
                .argument(),
        );
        tx.popup_menu(menu, "quality", |s: &mut Self, choice, tx| {
            if let Some(id) = choice {
                let quality = settings::Quality::parse(id);
                if let Some(editor) = &mut s.editor {
                    editor.draft.profile.recipe.quality = quality;
                } else {
                    s.choose_quality(quality, tx);
                }
            }
        });
    }

    fn stop_collecting(&mut self, tx: &mut Tx) {
        self.settings.collect = false;
        self.collector = None;
        self.save_settings(tx);
    }

    fn sync_collector(&mut self) {
        self.collector = None;
        if self.settings.collect
            && !self.headless
            && let Some(app) = self.app.clone()
        {
            self.last_revision = Some(clipboard::revision());
            self.collector = Some(rune::clipboard::on_changed(move || {
                app.update(|s, tx| s.paste(true, tx));
            }));
        }
    }

    fn pause_collection(&mut self, tx: &mut Tx) {
        let paused = self
            .clipboard_pause
            .is_some_and(|until| until > Instant::now());
        self.clipboard_pause = if paused {
            None
        } else {
            Some(Instant::now() + Duration::from_secs(900))
        };
        if !paused {
            tx.wake_after(Duration::from_secs(900));
        }
        self.notify(
            if paused {
                "Collection resumed"
            } else {
                "Collection paused for 15 minutes"
            },
            tx,
        );
    }

    fn toggle_collection(&mut self, tx: &mut Tx) {
        self.settings.collect = !self.settings.collect;
        self.clipboard_pause = None;
        self.sync_collector();
        self.save_settings(tx);
    }

    fn paste(&mut self, background: bool, tx: &mut Tx) {
        if background
            && (self.clipboard_pause.is_some_and(|t| Instant::now() < t)
                || workflows::excluded(&self.settings.exclusions))
        {
            return;
        }
        if background
            && (self.collector.is_none() || self.last_revision == Some(clipboard::revision()))
        {
            return;
        }
        if !background {
            self.expand(true, tx);
        }
        match clipboard::read(background, self.queue.available_bytes()) {
            Ok(batch) => {
                self.last_revision = Some(batch.revision);
                if batch.inputs.is_empty() {
                    if !background {
                        self.notify("Copy an image, video file or PDF first", tx);
                    }
                    return;
                }
                let replace = if background {
                    !self.settings.replace.is_empty()
                        && batch.inputs.iter().all(|i| {
                            self.settings.replace.split(',').any(|part| {
                                part.trim().eq_ignore_ascii_case(&job::extension(
                                    std::path::Path::new(&i.name(0)),
                                ))
                            })
                        })
                } else {
                    self.settings.copy_back && (batch.single_image || batch.complete)
                };
                let auto = (replace && batch.complete).then_some(batch.revision);
                self.add(batch.inputs, auto, background, tx);
            }
            Err(msg) => {
                if background && msg == clipboard::FULL {
                    self.stop_collecting(tx);
                }
                self.notify(msg, tx);
            }
        }
    }

    fn copy(&mut self, id: Option<u64>, expected: Option<isize>, tx: &mut Tx) {
        let ids = id.map_or_else(|| self.queue.ids(false), |id| vec![id]);
        self.copy_ids(&ids, expected, false, tx)
    }

    fn copy_ids(&mut self, ids: &[u64], expected: Option<isize>, force_file: bool, tx: &mut Tx) {
        let files = match self.queue.check(ids, &self.settings.profile.limits) {
            Ok(files) => files,
            Err(e) => {
                self.notify(e, tx);
                return;
            }
        };
        let refs = ids
            .iter()
            .map(|id| {
                force_file
                    || (expected.is_some()
                        && self
                            .queue
                            .items
                            .iter()
                            .any(|r| r.id == *id && r.source.file_ref))
            })
            .collect::<Vec<_>>();
        match clipboard::write(&files, expected, &refs, self.settings.retain_hours) {
            Ok(rev) => {
                self.last_revision = Some(rev);
                self.notify("Copied selection", tx);
            }
            Err(msg) => self.notify(msg, tx),
        }
    }
    fn remove(&mut self, id: u64, tx: &mut Tx) {
        self.queue.remove(id);
        self.message = None;
        self.expand(true, tx);
        self.pump();
    }

    fn cancel_all(&mut self, tx: &mut Tx) {
        self.background_fit = false;
        self.queue.cancel_all();
        self.checkpoint();
        self.message = None;
        if self.expanded {
            self.expand(true, tx);
        }
    }

    fn clear(&mut self, tx: &mut Tx) {
        self.background_fit = false;
        self.queue.clear();
        self.checkpoint();
        self.message = None;
        if self.expanded {
            self.expand(true, tx);
        }
    }

    fn toggle_pause(&mut self, tx: &mut Tx) {
        self.settings.automatic = !self.settings.automatic;
        self.queue.automatic(self.settings.automatic);
        self.message = None;
        self.save_settings(tx);
        self.pump();
    }

    fn compress_now(&mut self, tx: &mut Tx) {
        self.queue.release_batch();
        self.background_fit = true;
        self.clear_detail();
        self.expand(true, tx);
        self.pump();
    }

    fn choose(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose media or PDFs".into(),
            allow_directories: true,
            filters: vec![(
                "Media and PDFs".into(),
                job::EXTENSIONS.iter().map(|ext| ext.to_string()).collect(),
            )],
            ..Default::default()
        };
        tx.open_files(options, |s: &mut Self, result, tx| match result {
            Ok(Some(paths)) => s.drop_files(&paths, tx),
            Ok(None) => (),
            Err(_) => s.notify("Drop files here instead", tx),
        });
    }
}

fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Command('m') {
        s.collapse(tx);
        return true;
    }
    // While editing, text commands belong to the focused field. In particular,
    // pasting a limit must never collect the clipboard or start a job.
    if s.expanded && (s.editor.is_some() || s.preview_view.is_some()) {
        match event.key {
            Key::Escape => s.back(tx),
            Key::Command('s') if s.editor.is_some() => s.save_editor(editor::Apply::Save, tx),
            Key::Command('w' | 'h') => s.hide(tx),
            Key::Command('q') => tx.quit(),
            Key::Command('f') => s.edit_page(editor::Page::Limits, tx),
            Key::Command(',') => s.edit_page(editor::Page::General, tx),
            _ => return false,
        }
        return true;
    }
    match event.key {
        Key::Command('v') => s.paste(false, tx),
        Key::Command('o') => s.choose(tx),
        Key::Command('c') => s.copy(None, None, tx),
        Key::Command('a') => s.select_all(),
        Key::Command('s') => s.save_as(tx),
        Key::Command('z') => s.restore(tx),
        Key::Text(ref t) if t == " " => s.preview(tx),
        Key::Command('f') => s.edit_page(crate::editor::Page::Limits, tx),
        Key::Command(',') => s.toggle_settings(tx),
        Key::Enter if s.queue.held() > 0 && s.expanded => s.compress_now(tx),
        Key::Command('.') => s.cancel_all(tx),
        Key::Enter if !s.expanded => s.expand(true, tx),
        Key::Escape if s.expanded => s.collapse(tx),
        Key::Escape | Key::Command('w' | 'h') => s.hide(tx),
        Key::Command('q') => tx.quit(),
        _ => return false,
    }
    true
}

fn main() {
    if let Some(arg) = std::env::args_os().nth(1)
        && (arg == "--png-worker" || arg == "--queue-worker" || arg == "--tiff-worker")
    {
        if let Err(error) = job::worker(
            arg != "--png-worker",
            arg == "--tiff-worker",
            settings::Quality::parse(&std::env::args().nth(2).unwrap_or_default()),
        ) {
            eprintln!("{error}");
            std::process::exit(2);
        }
        return;
    }
    if let Some(arg) = std::env::args_os().nth(1)
        && arg == "compress"
    {
        let args: Vec<String> = std::env::args().skip(2).collect();
        std::process::exit(cli::main(&args));
    }
    if let Some(arg) = std::env::args_os().nth(1)
        && arg == "mcp"
    {
        std::process::exit(mcp::main());
    }
    let app = App::new(AppSpec::<State> {
        min_size: Some(panel::DROP_SIZE),
        families: ("system-ui", "ui-monospace"),
        on_key: Some(on_key),
        poll: Some(|s, time, tx| {
            if s.visibility.exit.is_some() {
                s.tick_exit(time, tx);
                return true;
            }
            if s.clipboard_pause.is_some_and(|t| t <= Instant::now()) {
                s.clipboard_pause = None;
                return true;
            }
            // AppKit follows the pointer immediately. Only the artwork
            // inside the floating icon responds on the animation clock.
            let active = s.queue.running() || s.hovering || !s.exported.is_empty();
            let changed = !s.visibility.hidden
                && (!s.expanded || s.grab.is_none())
                && s.liquid.tick(time, tx, s.settings.motion, active);
            s.visibility
                .animate_icon(time, active && s.settings.motion && !s.liquid.reduced.get());
            let show_zone = s.expanded
                && !s.visibility.hidden
                && s.editor.is_none()
                && s.preview_view.is_none()
                && s.queue.items.is_empty();
            if !show_zone {
                s.zone.over = false;
                s.zone.pointer = 0.;
            }
            let zone_changed = s.grab.is_none()
                && s.zone.tick(
                    time,
                    tx,
                    show_zone && s.settings.motion && !s.liquid.reduced.get(),
                    s.hovering,
                );
            if s.queue.running() {
                tx.wake_after(Duration::from_millis(300));
                let now = s
                    .queue
                    .items
                    .iter()
                    .find_map(|r| {
                        if let queue::Phase::Running(t) = &r.phase {
                            Some(t.percent())
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                if now != s.last_progress {
                    s.last_progress = now;
                    return true;
                }
            }
            if s.message
                .as_ref()
                .is_some_and(|(_, until)| Instant::now() >= *until)
            {
                s.message = None;
                return true;
            }
            changed || zone_changed
        }),
        ..AppSpec::new(
            "RustyClipper",
            panel::DROP_SIZE,
            State::default,
            panel::view,
        )
    })
    .ambient_fps(60.)
    .unfocused_fps(60.)
    .pointer_dispatch(rune::PointerDispatch::Immediate)
    .on_window_event(drop_motion::window_event)
    .on_close_request(|s, tx| {
        s.hide(tx);
        rune::CloseResponse::Defer
    })
    .on_reopen(|s, _, tx| {
        s.reveal(tx);
        true
    })
    .on_close(|s, _| {
        s.grab = None;
        s.window = None;
    })
    .resize_anchor(rune::ResizeAnchor::TopRight)
    .on_quit(|s, _| {
        native::disconnect();
        s.collector = None;
        s.checkpoint();
        workflows::notify_watcher_stop(&mut s.watch_token);
        s.queue.clear();
    })
    .window_options(
        WindowOptions::default()
            .borderless(true)
            .transparent(true)
            .resizable(false)
            .always_on_top(true)
            .macos(|m| m.shadow(true)),
    );
    let handle = app.handle();
    let headless = rune::is_headless();
    // Optional local diagnostic. Use Metal's presentation clock rather than
    // counting requests to draw. Don't read preferences or the clipboard.
    if !headless
        && std::env::args_os()
            .nth(1)
            .is_some_and(|a| a == "--measure-motion")
    {
        let mut start = None;
        std::thread::spawn(move || {
            for _ in 0..7 {
                std::thread::sleep(Duration::from_millis(600));
                handle.update(|s, _| s.liquid.kick(1.));
            }
            handle.quit();
        });
        app.accessory()
            .on_frame_presented(move |frame| {
                if let Some(at) = frame.presented_at() {
                    let t = at.saturating_duration_since(*start.get_or_insert(at));
                    println!("{}", t.as_micros());
                }
            })
            .run();
        return;
    }
    app.handle().update(move |s, _| {
        if !headless {
            s.buttons = native::buttons(&handle);
        }
        s.app = Some(handle);
        s.headless = headless;
        #[cfg(feature = "tooling")]
        if headless && let Ok(config) = std::env::var("RUSTYCLIPPER_TEST_SETTINGS") {
            s.settings = serde_json::from_str(&config).expect("Invalid test settings");
            s.queue.automatic(s.settings.automatic);
        }
        if !headless {
            s.settings = settings::Settings::load();
            s.queue.automatic(s.settings.automatic);
            s.sync_collector();
            s.start_workflows();
        }
    });
    if headless {
        app.run();
        return;
    }
    // Edge placement is only a launch preference. A persistent placement
    // request would put the window back there on a display scale change.
    let owner = app.handle();
    let mut first = true;
    let app = app.on_window(move |window| {
        let window = window.clone();
        let initial = std::mem::take(&mut first);
        owner.update(move |s, _| {
            if initial {
                drop_motion::dock_once(&window, s.settings.dock_right);
            }
            s.window = Some(window);
        });
    });
    let app = app.on_open_files(|s, files, tx| {
        s.drop_files(files, tx);
        s.reveal(tx);
    });
    let app = if settings::Settings::load().shortcut {
        app.global_shortcut("cmd+shift+u", State::open_tray)
    } else {
        app
    };
    match visibility::tray(app.handle()) {
        Ok(tray) => {
            let tray = std::sync::Arc::new(tray);
            let menu = std::sync::Arc::downgrade(&tray);
            app.handle().update(move |s, _| s.visibility.menu = menu);
            app.accessory()
                .keep_running()
                .release_surface_when_hidden(Duration::from_secs(5))
                .release_gpu_when_closed()
                .run()
        }
        Err(error) => {
            eprintln!("Menu bar unavailable: {error}");
            app.run();
        }
    }
}
