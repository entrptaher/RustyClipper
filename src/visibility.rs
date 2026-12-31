//! Keep the tray alive when its window goes away. Only Quit tears down work.
use crate::drop_motion::RestorePoint;
use crate::{State, panel};
use rune::{AppHandle, PopupItem, PopupMenu, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};
use std::{sync::Weak, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Drop,
    MenuBar,
}

pub struct Exit {
    pub destination: Destination,
    start: Option<f64>,
    pub progress: f32,
}

#[derive(Default)]
pub struct Visibility {
    pub menu: Weak<Tray>,
    pub hidden: bool,
    pub over_drop: bool,
    icon_frame: Option<u64>,
    pub exit: Option<Exit>,
    restore: Option<RestorePoint>,
}

const VISIBLE_TIP: &str = "RustyClipper · Click to hide · Right-click for options";
const HIDDEN_TIP: &str = "Show RustyClipper · Right-click for options";

fn menu(hidden: bool) -> Vec<TrayItem> {
    let mut items = vec![
        TrayItem::action("open", "Open Tray"),
        TrayItem::action("drop", "Show Floating Icon"),
    ];
    if !hidden {
        items.push(
            TrayItem::action("hide", "Hide to Menu Bar").key_equivalent("cmd+w".parse().unwrap()),
        );
    }
    items.extend([
        TrayItem::Separator,
        TrayItem::action("settings", "Settings…").key_equivalent("cmd+,".parse().unwrap()),
        TrayItem::action("pause", "Pause or Resume Collection for 15 min"),
        TrayItem::action("cancel", "Cancel All Jobs"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit RustyClipper").key_equivalent("cmd+q".parse().unwrap()),
    ]);
    items
}

impl Visibility {
    // The status item is tiny. Update it at 12 Hz, then restore it once.
    pub fn animate_icon(&mut self, time: f64, active: bool) {
        let frame = active.then_some((time * 12.) as u64);
        if self.icon_frame == frame {
            return;
        }
        self.icon_frame = frame;
        if let Some(bar) = self.menu.upgrade() {
            let stretch = frame.map_or(0., |n| -0.12 * (1. - (n as f32 * 0.46).cos()));
            let _ = bar.set_icon(TrayIcon::rgba(
                44,
                44,
                crate::liquid::render(44, stretch, 0.),
            ));
        }
    }

    pub fn stop_exit(&mut self) {
        if self
            .exit
            .take()
            .is_some_and(|exit| exit.destination == Destination::MenuBar)
            && let Some(bar) = self.menu.upgrade()
        {
            bar.set_highlighted(false);
        }
    }

    fn set_hidden(&mut self, hidden: bool) {
        self.over_drop = false;
        if self.hidden == hidden {
            return;
        }
        self.hidden = hidden;
        if let Some(bar) = self.menu.upgrade() {
            bar.set_tooltip(if hidden { HIDDEN_TIP } else { VISIBLE_TIP });
            bar.set_accessibility_label(if hidden {
                "Show RustyClipper"
            } else {
                "Hide RustyClipper"
            });
            bar.set_menu(menu(hidden));
        }
    }
}

impl State {
    pub fn hide(&mut self, tx: &mut Tx) {
        self.dismiss(Destination::MenuBar, tx);
    }

    pub fn collapse(&mut self, tx: &mut Tx) {
        if self.expanded {
            self.dismiss(Destination::Drop, tx);
        }
    }

    fn dismiss(&mut self, destination: Destination, tx: &mut Tx) {
        if self.visibility.hidden || self.visibility.exit.is_some() {
            return;
        }
        self.grab = None;
        self.carry.clear();
        self.hovering = false;
        self.visibility.over_drop = false;
        tx.cancel_pointer();
        if !self.settings.motion || self.liquid.reduced.get() || !tx.window_visible() {
            self.finish_exit(destination, tx);
            return;
        }
        if destination == Destination::MenuBar
            && let Some(bar) = self.visibility.menu.upgrade()
        {
            bar.set_highlighted(true);
        }
        self.visibility.exit = Some(Exit {
            destination,
            start: None,
            progress: 0.,
        });
        tx.instant();
        tx.wake_after(Duration::ZERO);
    }

    pub fn tick_exit(&mut self, time: f64, tx: &mut Tx) {
        let Some(exit) = &mut self.visibility.exit else {
            return;
        };
        // Start on the first rendered tick, even after a long idle period.
        let duration = match (exit.destination, self.expanded) {
            (Destination::Drop, _) => 0.225,
            (Destination::MenuBar, true) => 0.36,
            (Destination::MenuBar, false) => 0.26,
        };
        exit.progress = ((time - *exit.start.get_or_insert(time)) / duration).clamp(0., 1.) as f32;
        tx.instant();
        if exit.progress >= 1. || self.liquid.reduced.get() || !self.settings.motion {
            let target = exit.destination;
            self.finish_exit(target, tx);
        } else {
            tx.wake_after(Duration::ZERO);
        }
    }

    fn finish_exit(&mut self, destination: Destination, tx: &mut Tx) {
        self.visibility.stop_exit();
        tx.instant();
        if destination == Destination::Drop {
            self.expand(false, tx);
        } else if self.visibility.menu.upgrade().is_some() || self.headless {
            self.visibility.restore = self.window.as_ref().and_then(RestorePoint::capture);
            self.visibility.set_hidden(true);
            if let Some(app) = &self.app {
                app.hide();
            }
        } else {
            // If menu bar creation failed, the regular app still has a Dock icon.
            tx.hide_app();
        }
    }

    pub fn reveal(&mut self, tx: &mut Tx) {
        self.visibility.stop_exit();
        let size = self.requested_size.unwrap_or(panel::DROP_SIZE);
        if let Some(frame) = self.visibility.restore.take().and_then(|r| r.frame(size)) {
            tx.set_window_frame(frame);
        }
        self.visibility.set_hidden(false);
        self.liquid.kick(0.86);
        if let Some(app) = &self.app {
            app.open();
        }
        tx.instant();
    }

    pub fn open_tray(&mut self, tx: &mut Tx) {
        self.clear_detail();
        self.expand(true, tx);
        self.reveal(tx);
    }

    fn toggle_visibility(&mut self, tx: &mut Tx) {
        if self.visibility.hidden
            || self.visibility.exit.is_some()
            || self
                .app
                .as_ref()
                .is_some_and(|app| !app.is_visible() || app.is_minimized() == Some(true))
        {
            self.reveal(tx);
        } else {
            self.hide(tx);
        }
    }

    pub fn drop_menu(&mut self, point: rune::PointerPress, tx: &mut Tx) {
        let menu = PopupMenu::new()
            .item(PopupItem::new("open", "Open Tray"))
            .item(PopupItem::new("hide", "Hide to Menu Bar"))
            .item(PopupItem::new("settings", "Settings…"))
            .separator()
            .item(PopupItem::new("quit", "Quit RustyClipper"));
        tx.popup_menu(menu, point, |s: &mut State, action, tx| match action {
            Some("open") => s.expand(true, tx),
            Some("hide") => s.hide(tx),
            Some("settings") => s.toggle_settings(tx),
            Some("quit") => tx.quit(),
            _ => {}
        });
    }
}

pub fn tray(app: AppHandle<State>) -> Result<Tray, rune::TrayError> {
    let icon = TrayIcon::rgba(44, 44, panel::drop_pixels(44));
    let spec = TraySpec::new("app.rustyclipper", "RustyClipper", icon)
        .tooltip(VISIBLE_TIP)
        .accept_file_drops(true)
        .menu(menu(false));
    Tray::new(spec, move |event| match event {
        TrayEvent::Activate { .. } => app.update(State::toggle_visibility),
        TrayEvent::Menu(id) => match id.as_str() {
            "open" => app.update(State::open_tray),
            "drop" => app.update(|s, tx| {
                if s.visibility.hidden {
                    s.expand(false, tx);
                    s.reveal(tx);
                } else {
                    s.collapse(tx);
                }
            }),
            "hide" => app.update(State::hide),
            "settings" => app.update(|s, tx| {
                s.edit_page(crate::editor::Page::General, tx);
                s.reveal(tx);
            }),
            "pause" => app.update(|s, tx| s.pause_collection(tx)),
            "cancel" => app.update(State::cancel_all),
            "quit" => app.quit(),
            _ => {}
        },
        TrayEvent::FilesDropped(files) => app.update(move |s, tx| {
            s.drop_files(&files, tx);
            s.reveal(tx);
        }),
        _ => (),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{job::Input, settings::Quality};
    use rune::{Env, Runtime};

    fn tray_with_files(count: usize) -> Runtime<State> {
        let mut state = State {
            headless: true,
            expanded: true,
            ..Default::default()
        };
        if count > 0 {
            state.queue.automatic(false);
            state.settings.automatic = false;
            state
                .queue
                .add((0..count).map(|_| Input::Image(vec![])).collect(), None)
                .unwrap();
        }
        let size = panel::size(&state);
        state.requested_size = Some(size);
        let mut rt = Runtime::new(state, panel::view, size, Env::new(true, 2.));
        rt.frame(0.);
        rt
    }

    fn tap(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.);
    }

    #[test]
    fn menu_has_a_separate_quit_and_hides_only_when_visible() {
        assert_eq!(menu(false).len(), menu(true).len() + 1);
        assert!(
            menu(true)
                .iter()
                .any(|x| matches!(x,TrayItem::Action{id,..} if id=="open"))
        );
    }

    #[test]
    fn quality_picker_changes_only_selected_unlocked_waiting_files() {
        let mut rt = tray_with_files(3);
        let size = rt.state.requested_size;
        rt.state.queue.items[1].locked = true;
        rt.state.queue.items[2].selected = false;
        tap(&mut rt, "quality");
        assert_eq!(rt.popup_menu().unwrap().selected_id(), Some("smart"));
        rt.resolve_popup(Some("aggressive")).unwrap();
        rt.frame(0.);
        assert!(rt.state.editor.is_none());
        assert_eq!(rt.state.requested_size, size);
        assert_eq!(rt.state.settings.recipe().quality, Quality::Aggressive);
        let rows = &rt.state.queue.items;
        assert_eq!(rows[0].recipe.quality, Quality::Aggressive);
        assert_eq!(rows[1].recipe.quality, Quality::Smart);
        assert_eq!(rows[2].recipe.quality, Quality::Smart);
        tap(&mut rt, "quality");
        assert_eq!(rt.popup_menu().unwrap().selected_id(), Some("aggressive"));
        rt.resolve_popup(None).unwrap();
        assert_eq!(rt.state.settings.quality, Quality::Aggressive);
    }

    #[test]
    fn quick_limits_respect_scope_and_waiting_selection() {
        let mut rt = tray_with_files(3);
        rt.state.queue.items[1].locked = true;
        rt.state.queue.items[2].selected = false;
        for (choice, total, each) in [
            ("total-10", 10_000_000, 0),
            ("each-20", 0, 20_000_000),
            ("none", 0, 0),
        ] {
            tap(&mut rt, "limits");
            rt.resolve_popup(Some(choice)).unwrap();
            rt.frame(0.);
            assert!(rt.state.editor.is_none());
            let active = rt.state.settings.recipe();
            assert_eq!((active.batch_limits.total, active.target), (total, each));
            let rows = &rt.state.queue.items;
            assert_eq!(rows[0].recipe.batch_limits, active.batch_limits);
            assert_eq!(rows[0].recipe.target, each);
            assert_eq!(rows[1].recipe.batch_limits, Default::default());
            assert_eq!(rows[2].recipe.batch_limits, Default::default());
        }
    }

    #[test]
    fn settings_fits_the_same_window_at_every_queue_height() {
        for count in 0..=5 {
            let mut rt = tray_with_files(count);
            let size = rt.state.requested_size.unwrap();
            tap(&mut rt, "settings");
            assert!(rt.state.editor.is_some());
            assert_eq!(rt.state.requested_size, Some(size));
            for (tab, keys) in [
                ("general", ["login", "notify", "motion"]),
                ("targets", ["name", "total", "each"]),
                ("export", ["quality", "image-format", "smart"]),
                ("automation", ["auto", "watch", "return"]),
            ] {
                tap(&mut rt, tab);
                assert_eq!(rt.state.requested_size, Some(size));
                for key in keys
                    .into_iter()
                    .chain(["done", "cancel-editor", "collapse"])
                {
                    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
                    assert!(
                        x > 0. && y > 0. && x < size.0 && y < size.1,
                        "{key} at {x},{y} in {size:?}"
                    );
                }
            }
            tap(&mut rt, "done");
            assert!(rt.state.editor.is_none());
            assert_eq!(rt.state.requested_size, Some(size));
        }
    }

    #[test]
    fn drop_stays_at_the_same_screen_point_until_the_resize_lands() {
        for count in [0, 1, 5] {
            let mut rt = tray_with_files(count);
            let (width, _) = rt.state.requested_size.unwrap();
            rt.update(State::collapse);
            for time in [0., 0.21, 0.23] {
                rt.update(|s, tx| s.tick_exit(time, tx));
                rt.frame(1. / 60.);
                if time > 0. {
                    // Rune draws the new view once in the old window.
                    assert_eq!(rt.find("drop"), Some((width - 38., 38.)));
                }
            }
            assert!(!rt.state.expanded);
            rt.set_viewport(panel::DROP_SIZE, 2.);
            rt.frame(1. / 60.);
            assert_eq!(rt.find("drop"), Some((38., 38.)));
            assert_eq!(rt.state.queue.items.len(), count);
        }
    }

    #[test]
    fn hide_and_restore_keep_the_queue_selection_and_settings() {
        let mut rt = tray_with_files(2);
        rt.state.queue.items[1].selected = false;
        let ids = rt.state.queue.ids(false);
        tap(&mut rt, "settings");
        rt.update(State::hide);
        assert!(rt.state.visibility.exit.is_some());
        rt.update(|s, tx| s.tick_exit(45., tx));
        rt.update(|s, tx| s.tick_exit(45.4, tx));
        assert!(rt.state.visibility.hidden);
        rt.update(State::toggle_visibility);
        assert!(!rt.state.visibility.hidden);
        assert!(rt.state.expanded && rt.state.editor.is_some());
        assert_eq!(rt.state.queue.items.len(), 2);
        assert_eq!(rt.state.queue.ids(false), ids);
        rt.update(State::open_tray);
        assert!(rt.state.editor.is_none());
    }

    #[test]
    fn reveal_interrupts_an_exit_and_reduced_motion_skips_it() {
        let mut rt = tray_with_files(0);
        rt.update(State::hide);
        rt.update(State::toggle_visibility);
        rt.update(|s, tx| s.tick_exit(35., tx));
        assert!(!rt.state.visibility.hidden && rt.state.visibility.exit.is_none());
        rt.state.liquid.reduced.set(true);
        rt.update(State::collapse);
        assert!(!rt.state.expanded);
        assert_eq!(rt.state.requested_size, Some(panel::DROP_SIZE));
        rt.state.settings.motion = false;
        rt.update(State::hide);
        assert!(rt.state.visibility.hidden && rt.state.visibility.exit.is_none());
    }
}
