use super::*;
use crate::{
    editor::{Apply, Editor, Page},
    job,
    settings::Quality,
};
use rune::{PopupItem, PopupMenu, text_input};

pub(super) fn actions(s: &State, e: &Editor, p: &Palette) -> El {
    let title = if e.file.is_some() { "Compress" } else { "Save" };
    let mut actions = row().gap(3.).items_center().child(
        button("cancel-editor", "Cancel", p)
            .h(29.)
            .px(9.)
            .child(text("Cancel").font(LABEL).color(p.muted))
            .on_press(State::back),
    );
    if e.file.is_none()
        && matches!(e.page, Page::Limits | Page::Export)
        && !s.queue.items.is_empty()
    {
        actions =
            actions.child(
                tool("apply-options", "Apply export settings", MORE, p).on_press(
                    |s: &mut State, tx: &mut Tx| {
                        let menu =
                            PopupMenu::new()
                                .item(
                                    PopupItem::new("waiting", "Save and apply to waiting files")
                                        .enabled(s.queue.items.iter().any(|r| {
                                            !r.locked && matches!(r.phase, Phase::Waiting)
                                        })),
                                )
                                .item(
                                    PopupItem::new("apply", "Save, apply and fit selection")
                                        .enabled(s.queue.selected().next().is_some()),
                                );
                        tx.popup_menu(menu, "apply-options", |s: &mut State, action, tx| {
                            match action {
                                Some("waiting") => s.save_editor(Apply::Waiting, tx),
                                Some("apply") => s.save_editor(Apply::Selection, tx),
                                _ => {}
                            }
                        });
                    },
                ),
            );
    }
    actions.child(
        button("done", title, p)
            .h(29.)
            .px(12.)
            .fill(p.button)
            .hover(p.button.mix(Color::WHITE, 0.12))
            .child(text(title).font(LABEL).color(Color::WHITE))
            .on_press(|s: &mut State, tx: &mut Tx| s.save_editor(Apply::Save, tx)),
    )
}

fn tabs(e: &Editor, p: &Palette) -> El {
    let mut bar = row().h(33.).w_full().items_center().gap(2.);
    for (key, title, page) in [
        ("general", "General", Page::General),
        ("targets", "Limits", Page::Limits),
        ("export", "Export", Page::Export),
        ("automation", "Automation", Page::Automation),
    ] {
        let active = page == e.page;
        bar = bar.child(
            button(key, title, p)
                .grow(1.)
                .h(31.)
                .role("tab")
                .checked(active)
                .fill(if active { p.soft } else { p.bg })
                .child(
                    text(title)
                        .font(LABEL)
                        .color(if active { p.accent } else { p.muted }),
                )
                .on_press(move |s: &mut State, tx: &mut Tx| s.edit_page(page, tx)),
        );
    }
    bar
}

fn line(label: &str, control: El, p: &Palette) -> El {
    row()
        .w_full()
        .h(40.)
        .items_center()
        .gap(8.)
        .child(text(label).grow(1.).font(LABEL).color(p.ink))
        .child(control)
}

fn toggle(
    key: &'static str,
    title: &'static str,
    enabled: bool,
    p: &Palette,
    change: fn(&mut Editor),
) -> El {
    line(
        title,
        switch(key, title, enabled, p)
            .h(36.)
            .on_press(move |s: &mut State| {
                if let Some(e) = s.editor.as_deref_mut() {
                    change(e)
                }
            }),
        p,
    )
}

fn field(
    e: &Editor,
    p: &Palette,
    key: &'static str,
    label: &str,
    placeholder: &str,
    width: f32,
) -> El {
    text_input(&e.fields[key], TextStyle::new(13., 450.))
        .key(key)
        .label(label)
        .single_line()
        .w(width)
        .h(28.)
        .px(8.)
        .py(6.)
        .radius(7.)
        .border(1., p.line)
        .fill(p.bg)
        .color(p.ink)
        .placeholder(placeholder, p.muted)
        .on_edit_opt(move |s: &mut State| s.editor.as_mut()?.fields.get_mut(key))
}

fn entry(
    e: &Editor,
    p: &Palette,
    key: &'static str,
    label: &str,
    placeholder: &str,
    unit: &str,
) -> El {
    let mut value = row().items_center().gap(6.).child(field(
        e,
        p,
        key,
        label,
        placeholder,
        if unit.is_empty() { 181. } else { 98. },
    ));
    if !unit.is_empty() {
        value = value.child(text(unit).w(32.).font(SMALL).color(p.muted));
    }
    line(label, value, p)
}

pub(super) fn picker(key: &'static str, title: &str, value: &str, p: &Palette) -> El {
    button(key, title, p)
        .h(28.)
        .px(7.)
        .gap(2.)
        .fill(p.soft)
        .child(text(value).font(LABEL).color(p.accent))
        .child(glyph(DOWN, p.accent))
}

fn folder(e: &Editor, p: &Palette, watch: bool) -> El {
    let (key, title, path, default) = if watch {
        ("watch-folder", "Watched folder", &e.draft.watch, "Choose…")
    } else {
        (
            "output-folder",
            "Save copies to",
            &e.draft.profile.recipe.folder,
            "Beside original",
        )
    };
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(if path.is_absolute() { "/" } else { default });
    let mut control = row().items_center().child(
        button(key, title, p)
            .px(9.)
            .h(28.)
            .fill(p.soft)
            .help(if path.is_absolute() {
                path.to_string_lossy().into_owned()
            } else {
                title.into()
            })
            .child(
                text(name)
                    .font(LABEL)
                    .max_w(168.)
                    .truncate()
                    .color(p.accent),
            )
            .on_press(move |s: &mut State, tx: &mut Tx| s.folder(watch, tx)),
    );
    if path.is_absolute() {
        control = control.child(
            tool(format!("clear-{key}"), "Clear folder", CLOSE, p)
                .on_press(move |s: &mut State| s.set_folder(watch, Default::default())),
        );
    }
    line(title, control, p)
}

fn general(e: &Editor, p: &Palette) -> El {
    let d = &e.draft;
    let label = if e.login_status == rune::LoginItemStatus::RequiresApproval {
        "Open at login · Approval required"
    } else {
        "Open at login"
    };
    col()
        .w_full()
        .child(toggle("login", label, e.login, p, |e| e.login = !e.login))
        .child(toggle("notify", "Notify when finished", d.notify, p, |e| {
            e.draft.notify = !e.draft.notify
        }))
        .child(
            toggle("motion", "Animations", d.motion, p, |e| {
                e.draft.motion = !e.draft.motion
            })
            .help("Follows Reduce Motion on your Mac"),
        )
        .child(
            toggle("shortcut", "Open tray with ⌘⇧U", d.shortcut, p, |e| {
                e.draft.shortcut = !e.draft.shortcut
            })
            .help("Takes effect on next launch"),
        )
        .child(
            toggle("right", "Start on the right", d.dock_right, p, |e| {
                e.draft.dock_right = !e.draft.dock_right
            })
            .help("Start at the left edge when off"),
        )
}

fn limits(e: &Editor, p: &Palette) -> El {
    let l = &e.draft.profile.limits;
    let unit = if l.binary { "MiB" } else { "MB" };
    col()
        .w_full()
        .child(line(
            "Preset",
            row()
                .items_center()
                .gap(6.)
                .child(field(e, p, "name", "Preset name", "Custom", 146.))
                .child(tool("presets", "Manage presets", MORE, p).on_press(State::preset_menu)),
            p,
        ))
        .child(entry(e, p, "total", "Total size", "No limit", unit))
        .child(entry(e, p, "each", "Per file", "No limit", unit))
        .child(line(
            "Size unit",
            picker("unit", "Size unit", unit, p).on_press(|s: &mut State, tx: &mut Tx| {
                let Some(e) = s.editor.as_ref() else { return };
                let menu = PopupMenu::picker(
                    [("mb", "MB"), ("mib", "MiB")],
                    if e.draft.profile.limits.binary {
                        "mib"
                    } else {
                        "mb"
                    },
                );
                tx.popup_menu(menu, "unit", |s: &mut State, choice, _| {
                    if let (Some(e), Some(id)) = (&mut s.editor, choice) {
                        e.draft.profile.limits.binary = id == "mib";
                    }
                });
            }),
            p,
        ))
        .child(
            entry(e, p, "reserve", "Headroom", "0", "%")
                .help("Reserve space below both size limits"),
        )
        .child(entry(e, p, "count", "Maximum files", "No limit", ""))
        .child(entry(
            e,
            p,
            "formats",
            "Allowed formats",
            "jpg, png, mp4",
            "",
        ))
}

fn automation(e: &Editor, p: &Palette) -> El {
    let d = &e.draft;
    col()
        .w_full()
        .child(toggle("auto", "Auto-compress", d.automatic, p, |e| {
            e.draft.automatic = !e.draft.automatic
        }))
        .child(toggle("watch", "Collect clipboard", d.collect, p, |e| {
            e.draft.collect = !e.draft.collect
        }))
        .child(
            toggle("return", "Copy smaller results back", d.copy_back, p, |e| {
                e.draft.copy_back = !e.draft.copy_back
            })
            .help("After a manual paste, only if the clipboard is unchanged"),
        )
        .child(folder(e, p, true))
        .child(
            toggle("recover", "Recover interrupted work", d.recover, p, |e| {
                e.draft.recover = !e.draft.recover
            })
            .help("Keep pending file references on this Mac"),
        )
        .child(
            entry(e, p, "replace", "Auto-replace types", "Off", "")
                .help("While collecting, replace unchanged copies only for these extensions"),
        )
        .child(entry(
            e,
            p,
            "exclude",
            "Excluded apps",
            "Names or bundle IDs",
            "",
        ))
        .child(entry(e, p, "hours", "Keep shared copies", "24", "hours"))
}

fn format_picker(e: &Editor, p: &Palette) -> El {
    let mut options = vec![("auto", "Auto")];
    if e.file.as_ref().is_some_and(|f| f.animated) {
        options.push(("gif", "Animated GIF"));
    } else {
        options.extend([
            ("jpg", "JPEG"),
            ("png", "PNG"),
            ("heic", "HEIC"),
            ("avif", "AVIF"),
        ]);
    }
    if cfg!(has_webp) {
        options.push(("webp", "WebP"));
    }
    let format = &e.draft.profile.recipe.image;
    let (id, label) = options
        .iter()
        .copied()
        .find(|(id, _)| id == format)
        .unwrap_or(options[0]);
    picker("image-format", "Image format", label, p).on_press(move |_: &mut State, tx: &mut Tx| {
        tx.popup_menu(
            PopupMenu::picker(options.iter().copied(), id),
            "image-format",
            |s: &mut State, choice, _| {
                if let (Some(e), Some(id)) = (&mut s.editor, choice) {
                    e.draft.profile.recipe.image = if id == "auto" {
                        String::new()
                    } else {
                        id.into()
                    };
                }
            },
        );
    })
}

fn export(e: &Editor, p: &Palette) -> El {
    let r = &e.draft.profile.recipe;
    let ext = e.file.as_ref().map_or("", |f| f.ext.as_str());
    let movie = job::MOVIES.contains(&ext);
    let audio = job::AUDIO.contains(&ext);
    let image = !movie && !audio && ext != "pdf";
    let detail = match r.quality {
        Quality::Smart => "Adapt to the content and check compressed images",
        Quality::Lossless => "Verify PNG pixels and keep other originals",
        Quality::Aggressive => "Prefer smaller files even if detail is lost",
        Quality::High => "Photo quality 90 · Full-size video · PDF 300 dpi",
        Quality::Balanced => "Photo quality 78 · Up to 1080p · PDF 180 dpi",
        Quality::Small => "Photo quality 60 · Up to 720p · PDF 110 dpi",
    };
    let mut body = col().w_full().child(line(
        "Compression mode",
        picker("quality", "Compression mode", r.quality.label(), p)
            .help(detail)
            .on_press(State::quality_menu),
        p,
    ));
    if e.file.is_some() {
        body = body.child(entry(
            e,
            p,
            "target",
            "File limit",
            "No limit",
            if e.draft.profile.limits.binary {
                "MiB"
            } else {
                "MB"
            },
        ));
    }
    if image {
        body = body
            .child(line("Image format", format_picker(e, p), p))
            .child(toggle(
                "smart",
                "Protect text and graphics",
                r.smart,
                p,
                |e| e.draft.profile.recipe.smart = !e.draft.profile.recipe.smart,
            ));
    }
    if movie || image {
        body = body
            .child(entry(e, p, "edge", "Maximum long edge", "Original", "px"))
            .child(toggle(
                "resize",
                "Allow resizing to fit",
                r.allow_resize,
                p,
                |e| e.draft.profile.recipe.allow_resize = !e.draft.profile.recipe.allow_resize,
            ))
            .child(toggle(
                "compatible",
                "Prioritize compatibility",
                r.compatible,
                p,
                |e| e.draft.profile.recipe.compatible = !e.draft.profile.recipe.compatible,
            ));
    }
    if movie || audio {
        body = body
            .child(entry(e, p, "start", "Trim start", "0", "sec"))
            .child(entry(e, p, "end", "Trim end", "End", "sec"));
        if movie {
            body = body.child(toggle("mute", "Remove audio", r.mute, p, |e| {
                e.draft.profile.recipe.mute = !e.draft.profile.recipe.mute
            }));
        }
    }
    if ext == "pdf" || e.file.is_none() {
        body = body.child(toggle("ocr", "Recognize text in scans", r.ocr, p, |e| {
            e.draft.profile.recipe.ocr = !e.draft.profile.recipe.ocr
        }));
    }
    body = body
        .child(toggle(
            "strip",
            "Remove location and author",
            r.strip,
            p,
            |e| e.draft.profile.recipe.strip = !e.draft.profile.recipe.strip,
        ))
        .child(toggle(
            "temporary",
            "Keep results in tray only",
            r.temporary,
            p,
            |e| e.draft.profile.recipe.temporary = !e.draft.profile.recipe.temporary,
        ));
    if !r.temporary {
        body = body.child(folder(e, p, false));
    }
    body
}

pub(super) fn view(s: &State, e: &Editor, p: &Palette) -> El {
    let (key, body) = match e.page {
        Page::General => ("general-list", general(e, p)),
        Page::Limits => ("limits-list", limits(e, p)),
        Page::Export => ("export-list", export(e, p)),
        Page::Automation => ("automation-list", automation(e, p)),
    };
    let mut root = col()
        .key("preferences")
        .px(14.)
        .radius(21.)
        .fill(p.bg)
        .w_full()
        .h_full()
        .border(1., p.line)
        .clip_rounded(21.)
        .child(header(s, p));
    let mut height = size(s).1 - 54. - 12.;
    if e.file.is_none() {
        root = root.child(tabs(e, p)).child(el().h(6.));
        height -= 39.;
    }
    if s.message.is_some() {
        height -= 24.;
    }
    root = root.child(
        col()
            .key(key)
            .w_full()
            .h(height)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(17.)
            .child(body.px(5.)),
    );
    if let Some((msg, _)) = &s.message {
        root = root.child(
            row().w_full().h(24.).items_center().child(
                text(msg.clone())
                    .role("status")
                    .font(SMALL)
                    .color(p.accent)
                    .truncate(),
            ),
        );
    }
    root
}
