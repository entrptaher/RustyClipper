mod preferences;
use crate::{
    State,
    queue::{Item, Phase},
};
use rune::{
    Color, Cursor, Cx, DragItem, El, LineCap, ScrollSpec, Shape, TextStyle, Tx, canvas, col, el,
    row, text,
};

pub const DROP_SIZE: (f32, f32) = (76., 76.);
const WIDTH: f32 = 458.;
const ROW: f32 = 65.;
const SMALL: TextStyle = TextStyle::new(12., 480.);
const LABEL: TextStyle = TextStyle::new(13., 570.);
const TITLE: TextStyle = TextStyle::new(16., 660.).tracking(-0.35);

pub fn size(s: &State) -> (f32, f32) {
    // Settings replaces the contents of the current tray, including when
    // a watched folder adds another file while preferences are open.
    if (s.editor.is_some() || s.preview_view.is_some())
        && let Some((WIDTH, h)) = s.requested_size
    {
        return (WIDTH, h);
    }
    let n = s.queue.items.len();
    let recovery = if !s.recovering.is_empty() { 39. } else { 0. };
    (
        WIDTH,
        if n == 0 {
            304. + recovery
        } else {
            216. + ROW * n.min(5) as f32 + recovery
        },
    )
}

pub fn drop_pixels(side: usize) -> Vec<u8> {
    crate::liquid::render(side, 0., 0.)
}

fn drop_image(s: &State, side: f32) -> El {
    el().size(side, side).pixels(&s.liquid.pixels)
}

fn payload(s: &State, ids: &[u64]) -> Result<DragItem, String> {
    let files = s.queue.check(ids, &s.settings.profile.limits)?;
    let paths = crate::handoff::snapshot(&files, s.settings.retain_hours)?;
    let item = paths
        .into_iter()
        .fold(DragItem::new().files_only(), |item, path| item.file(path));
    // The cursor artwork never becomes part of the file payload.
    Ok(
        if let Some(icon) =
            rune_transfer::DragImage::rgba(96, 96, &crate::liquid::render(96, -0.12, -0.05))
        {
            item.image(icon.size(48., 48.).hotspot(4., 4.))
        } else {
            item
        },
    )
}

pub(crate) fn begin_export(s: &mut State, tx: &mut Tx) {
    let ids = std::mem::take(&mut s.carry);
    match payload(s, &ids) {
        Ok(item) => {
            s.exported = ids;
            tx.start_drag_out(item);
        }
        Err(msg) => {
            s.expand(true, tx);
            s.notify(msg, tx);
        }
    }
}

fn drag_end(s: &mut State, outcome: rune::DragOutcome, tx: &mut Tx) {
    s.liquid.kick(1.);
    let ids = std::mem::take(&mut s.exported);
    if matches!(
        outcome,
        rune::DragOutcome::Copied | rune::DragOutcome::Linked
    ) {
        for id in ids {
            if let Some(row) = s.queue.row(id) {
                row.used = true;
                if !row.pinned {
                    row.selected = false;
                }
            }
        }
        s.notify("Drop accepted · Check your draft", tx);
    } else {
        s.notify("Drop canceled. Selection kept.", tx);
    }
}

fn floating(s: &State) -> El {
    let ready = s.queue.ready().count();
    let count = s.queue.selected().count();
    let fits = s
        .queue
        .check(&s.queue.ids(false), &s.settings.profile.limits)
        .is_ok();
    let badge = if ready != count && ready > 0 {
        format!("{ready}/{count}")
    } else if count == 0 && !s.queue.items.is_empty() {
        format!("+{}", s.queue.items.len())
    } else {
        count.to_string()
    };
    let width = if badge.len() > 2 { 36. } else { 24. };
    let mut bead = el()
        .key("drop")
        .role("button")
        .label(format!("Open RustyClipper, {count} items"))
        .size(DROP_SIZE.0, DROP_SIZE.1)
        .center()
        .cursor(Cursor::Grab)
        .child(
            drop_image(s, if s.hovering { 76. } else { 67. })
                .key("bead")
                .motion(rune::tok::motion::SNAPPY),
        )
        .on_secondary_press(State::drop_menu)
        .on_drag(crate::drop_motion::move_drop)
        .on_drag_end(drag_end);
    if s.hovering {
        bead = bead.child(glyph(PLUS, Color::WHITE).absolute(29., 37.));
    } else if !s.queue.items.is_empty() {
        let pending = s.queue.selected().any(Item::pending);
        bead = bead.child(
            row()
                .absolute(74. - width, 8.)
                .size(width, 24.)
                .center()
                .radius(12.)
                .fill(Color::srgb(0xfff5db))
                .border(1.5, Color::srgb(0xa53908))
                .child(text(badge).font(LABEL).color(Color::srgb(0x812803))),
        );
        if fits {
            bead = bead.child(glyph(CHECK, Color::WHITE).absolute(29., 37.));
        } else if count > 0 {
            let icon = if s.queue.running() {
                CLOCK
            } else if pending {
                PAUSE
            } else {
                WARNING
            };
            bead = bead.child(glyph(icon, Color::WHITE).absolute(29., 37.));
        }
    }
    if s.settings.collect {
        bead = bead.child(
            el().size(9., 9.)
                .absolute(52., 54.)
                .radius(5.)
                .border(2., Color::WHITE)
                .fill(Color::srgb(0xf7832a)),
        );
    }
    // Siblings keep a press on the close control out of the drag recognizer.
    let mut surface = el()
        .key("floating")
        .size(DROP_SIZE.0, DROP_SIZE.1)
        .on_hover_change(|s: &mut State, over, _| {
            if s.visibility.exit.is_some() {
                return;
            }
            s.visibility.over_drop = over;
            if over {
                s.liquid.kick(0.52);
            }
        })
        .child(bead);
    if s.visibility.over_drop && !s.hovering && s.grab.is_none() {
        surface = surface.child(
            el().key("hide-drop")
                .absolute(0., 0.)
                .size(28., 28.)
                .center()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .role("button")
                .label("Hide RustyClipper to the menu bar")
                .hover_scale(1.08)
                .press_scale(0.91)
                .child(
                    el().size(18., 18.)
                        .radius(9.)
                        .center()
                        .fill(Color::srgb(0x312c2a))
                        .border(1.25, Color::srgb(0xfff1de))
                        .child(glyph(CLOSE, Color::WHITE).scale(0.84)),
                )
                .on_press(State::hide),
        );
    }
    surface
}

struct Palette {
    bg: Color,
    ink: Color,
    muted: Color,
    accent: Color,
    button: Color,
    line: Color,
    soft: Color,
    hover: Color,
}

impl Palette {
    fn new(dark: bool) -> Self {
        let tint = |light, night| Color::srgb(if dark { night } else { light });
        Self {
            bg: tint(0xfffcf6, 0x201d1a),
            ink: tint(0x271e18, 0xfff7ed),
            muted: tint(0x736356, 0xcbbfb2),
            accent: tint(0xa43c09, 0xffa761),
            button: tint(0xbc440d, 0xc64b11),
            line: tint(0xe9ded0, 0x494039),
            soft: tint(0xffecd7, 0x40291c),
            hover: tint(0xf4deca, 0x513624),
        }
    }
}

const GEAR: &str = "M 2 5 H 5 M 9 5 H 16 M 2 13 H 10 M 14 13 H 16 M 9 5 A 2 2 0 1 1 5 5 A 2 2 0 1 1 9 5 M 14 13 A 2 2 0 1 1 10 13 A 2 2 0 1 1 14 13";
const PLUS: &str = "M 9 3 V 15 M 3 9 H 15";
const CLOSE: &str = "M 4.5 4.5 L 13.5 13.5 M 13.5 4.5 L 4.5 13.5";
const DOWN: &str = "M 5 7 L 9 11 L 13 7";
const COPY: &str = "M 6 8 Q 6 6 8 6 H 14 Q 16 6 16 8 V 14 Q 16 16 14 16 H 8 Q 6 16 6 14 Z M 3 12 Q 2 12 2 10 V 4 Q 2 2 4 2 H 10 Q 12 2 12 3";

const PAUSE: &str = "M 6 4 V 14 M 12 4 V 14";
const CLOCK: &str = "M 9 2 A 7 7 0 1 0 9 16 A 7 7 0 1 0 9 2 M 9 5 V 9 L 12 11";
const CHECK: &str = "M 3 9 L 7 13 L 15 5";
const TRASH: &str =
    "M 2.5 5 H 15.5 M 6 5 V 3 H 12 V 5 M 4 5 L 5 15.5 H 13 L 14 5 M 7.5 8 V 12 M 10.5 8 V 12";
const STOP: &str =
    "M 9 1.5 A 7.5 7.5 0 1 0 9 16.5 A 7.5 7.5 0 1 0 9 1.5 M 6.5 6.5 H 11.5 V 11.5 H 6.5 Z";
const WARNING: &str =
    "M 9 1.5 A 7.5 7.5 0 1 0 9 16.5 A 7.5 7.5 0 1 0 9 1.5 M 9 5 V 10 M 9 12.5 V 13";
const PHOTO: &str = "M 2 4 Q 2 2 4 2 H 14 Q 16 2 16 4 V 14 Q 16 16 14 16 H 4 Q 2 16 2 14 Z M 2 13 L 7 8 L 11 12 L 13 10 L 16 13 M 12 6 v 0.5";

fn glyph(path: &str, ink: Color) -> El {
    canvas(Shape::new().stroke_svg(path, 1.55, LineCap::Round, ink)).size(18., 18.)
}

fn button(key: impl Into<String>, title: &str, p: &Palette) -> El {
    row()
        .key(key.into())
        .role("button")
        .label(title)
        .focusable(true)
        .center()
        .cursor(Cursor::Pointer)
        .radius(8.)
        .hover(p.hover)
        .hover_group()
        .press(p.line)
        .press_scale(0.96)
}

fn tool(key: impl Into<String>, title: &str, path: &str, p: &Palette) -> El {
    button(key, title, p)
        .size(28., 28.)
        .help(title)
        .child(glyph(path, p.muted).group_scale(1.14))
}

fn scale(n: usize) -> String {
    match n {
        0..1000 => format!("{n} B"),
        1000..1_000_000 => format!("{:.1} KB", n as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.2} MB", n as f64 / 1e6),
        _ => format!("{:.2} GB", n as f64 / 1e9),
    }
}

fn header(s: &State, p: &Palette) -> El {
    let mut controls = el().size(47., 30.).key("window-controls");
    if let Some(buttons) = &s.buttons
        && s.visibility.exit.is_none()
    {
        controls = controls.native_view(buttons);
    }
    let title = if let Some(editor) = &s.editor {
        editor.file.as_ref().map_or("Settings", |f| f.name.as_str())
    } else if s.preview_view.is_some() {
        "Preview"
    } else {
        "RustyClipper"
    };
    let head = row()
        .h(54.)
        .w_full()
        .items_center()
        .gap(4.)
        .child(controls)
        .child(
            button("collapse", "Collapse to floating icon", p)
                .size(28., 30.)
                .help("Collapse to floating icon")
                .child(drop_image(s, 25.).group_scale(1.1))
                .on_hover_change(|s: &mut State, over, _| {
                    if over {
                        s.liquid.kick(0.85)
                    }
                })
                .on_press(State::collapse),
        )
        .child(
            row()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .h_full()
                .items_center()
                .key("tray-grip")
                .cursor(Cursor::Grab)
                .on_drag(crate::drop_motion::move_header)
                .child(text(title).grow(1.).truncate().font(TITLE).color(p.ink)),
        );
    if let Some(e) = &s.editor {
        return head.child(preferences::actions(s, e, p));
    }
    if s.preview_view.is_some() {
        return head.child(
            button("done", "Done", p)
                .h(29.)
                .px(12.)
                .fill(p.soft)
                .child(text("Done").font(LABEL).color(p.accent))
                .on_press(State::back),
        );
    }
    head.child(tool("choose", "Add files  ⌘O", PLUS, p).on_press(State::choose))
        .child(
            button("paste", "Paste files", p)
                .h(29.)
                .px(10.)
                .gap(7.)
                .fill(p.button)
                .hover(p.button.mix(Color::WHITE, 0.1))
                .press(p.button.mix(Color::BLACK, 0.1))
                .child(text("Paste").font(LABEL).color(Color::WHITE))
                .child(text("⌘V").font(SMALL).color(Color::WHITE.alpha(0.85)))
                .on_press(|s: &mut State, tx: &mut Tx| s.paste(false, tx)),
        )
        .child(tool("settings", "Settings  ⌘,", GEAR, p).on_press(State::toggle_settings))
}

fn empty(s: &State, p: &Palette) -> El {
    let (width, height) = crate::liquid::DropZone::SIZE;
    col()
        .key("choose-area")
        .role("button")
        .label("Choose files")
        .focusable(true)
        .w_full()
        .h(145.)
        .center()
        .radius(14.)
        .gap(4.)
        .fill(p.soft)
        .hover(p.soft.mix(p.accent, 0.08))
        .cursor(Cursor::Pointer)
        .on_hover_change(|s: &mut State, over, tx| {
            s.zone.over = over;
            if !over {
                s.zone.pointer = 0.;
            }
            tx.wake_after(std::time::Duration::ZERO);
        })
        .on_pointer_move_local(|s: &mut State, pt, tx| {
            s.zone.pointer = (pt.x * 2. / pt.w.max(1.) - 1.).clamp(-1., 1.);
            tx.wake_after(std::time::Duration::ZERO);
            tx.live_only();
        })
        .child(
            el().size(width, 58.).child(
                el().key("drop-zone-art")
                    .size(width, height)
                    .absolute(0., 58. - height)
                    .pixels(&s.zone.pixels),
            ),
        )
        .child(
            text(if s.hovering {
                "Release to add"
            } else {
                "Drop images, video, audio or PDFs"
            })
            .font(TITLE)
            .color(p.ink),
        )
        .child(
            text(s.message.as_ref().map_or(
                if s.queue.paused {
                    "Queue paused · Click to choose files"
                } else {
                    "Choose files or paste with ⌘V"
                },
                |m| m.0.as_str(),
            ))
            .role("status")
            .font(SMALL)
            .color(p.muted),
        )
        .on_press(State::choose)
}

const MORE: &str = "M 3 9 h 0.5 M 8.8 9 h 0.5 M 14.5 9 h 0.5";
const VIDEO: &str = "M 2 4 H 11 V 14 H 2 Z M 11 7 L 16 4 V 14 L 11 11";
const DOC: &str = "M 3 2 H 10 L 15 7 V 16 H 3 Z M 10 2 V 7 H 15 M 6 10 H 12 M 6 13 H 10";
const GRIP: &str = "M4 4 h0.2 M4 9 h0.2 M4 14 h0.2 M10 4 h0.2 M10 9 h0.2 M10 14 h0.2";

fn check(key: String, label: &str, selected: bool, p: &Palette) -> El {
    let mut box_ = button(key, label, p)
        .size(19., 19.)
        .role("checkbox")
        .checked(selected)
        .radius(6.)
        .fill(if selected { p.button } else { p.bg })
        .border(
            1.,
            if selected {
                p.button
            } else {
                p.muted.alpha(0.6)
            },
        );
    if selected {
        box_ = box_
            .hover(p.button.mix(p.ink, 0.15))
            .child(glyph(CHECK, Color::WHITE));
    }
    box_
}

fn entry(item: &Item, p: &Palette, phase: f32) -> El {
    let id = item.id;
    let ext = crate::job::extension(&item.source.path);
    let kind = match ext.as_str() {
        "mp4" | "m4v" | "mov" | "mkv" | "webm" => VIDEO,
        "pdf" => DOC,
        "aac" | "m4a" | "mp3" | "wav" | "flac" | "aiff" | "aif" | "caf" => {
            "M3 7 V11 M6 4 V14 M9 2 V16 M12 5 V13 M15 7 V11"
        }
        _ => PHOTO,
    };
    let (title, detail, icon, color) = match &item.phase {
        Phase::Waiting => (
            item.name.clone(),
            format!("Queued  ·  {}", item.recipe.quality.label()),
            kind,
            p.muted,
        ),
        Phase::Running(token) => {
            let percent = token.percent();
            let mut label = "Compressing…".to_owned();
            if percent > 0 {
                let elapsed = item
                    .started
                    .map_or(0., |start| start.elapsed().as_secs_f64());
                let eta = elapsed * (100 - percent) as f64 / percent as f64;
                label = format!("Compressing  {percent}%");
                if eta > 2. {
                    label.push_str(&format!("  ·  ~{:.0}s left", eta));
                }
            }
            (item.name.clone(), label, CLOCK, p.accent)
        }
        Phase::Failed(error) => (item.name.clone(), error.clone(), WARNING, p.accent),
        Phase::Ready(out, _) => {
            let name = out
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let mut detail = if out.before > out.after {
                format!(
                    "{} → {}   −{}%",
                    scale(out.before),
                    scale(out.after),
                    (((out.before - out.after) * 100 + out.before / 2) / out.before).min(99)
                )
            } else if out.before == out.after
                && (out.info == "Original kept" || !item.recipe.requires_output(&ext))
            {
                format!("{} · Original kept", scale(out.after))
            } else {
                format!("{} · Converted", scale(out.after))
            };
            let risk = out.needs_review();
            if out.info.starts_with("Detail risk") {
                detail = out.info.clone();
            } else if out.info.contains("Check detail") {
                detail = format!("{} · Check detail", scale(out.after));
            }
            if item.used {
                detail.push_str(" · Used");
            }
            if item.locked {
                detail.push_str(" · Locked");
            }
            if item.pinned {
                detail.push_str(" · Pinned");
            }
            if item.is_watch {
                detail.push_str(" · Folder");
            }
            (name, detail, CHECK, if risk { p.accent } else { p.muted })
        }
    };
    let mut thumb = button(format!("preview-{id}"), "Preview or compare", p)
        .size(41., 41.)
        .radius(8.)
        .clip_rounded(8.)
        .fill(p.soft)
        .help("Compare with original · Space")
        .on_press(move |s: &mut State, tx: &mut Tx| s.preview_file(id, tx));
    thumb = match &item.phase {
        Phase::Ready(o, pixels)
            if item.recipe.quality != crate::settings::Quality::Lossless
                || o.info == "Lossless PNG" =>
        {
            thumb.pixels(pixels)
        }
        _ => thumb.child(glyph(icon, color)),
    };
    if let Phase::Running(token) = &item.phase {
        let percent = token.percent();
        let mut shape = Shape::new();
        for i in 0..28 {
            let angle = std::f32::consts::TAU * i as f32 / 28. - std::f32::consts::FRAC_PI_2;
            let (sin, cos) = angle.sin_cos();
            let lit = if percent == 0 {
                0.19 + 0.81 * (angle - phase).cos().max(0.).powi(3)
            } else if i * 100 < percent as usize * 28 {
                1.
            } else {
                0.16
            };
            shape = shape.stroke(
                vec![
                    [20. + 13.7 * cos, 20. + 13.7 * sin],
                    [20. + 17.3 * cos, 20. + 17.3 * sin],
                ],
                1.9,
                p.accent.alpha(lit),
            );
        }
        thumb = thumb.child(
            canvas(shape)
                .key(format!("progress-{id}"))
                .size(40., 40.)
                .absolute(0., 0.),
        );
    }
    let mut content = col()
        .key(format!("content-{id}"))
        .grow(1.)
        .shrink()
        .min_w(0.)
        .gap(4.)
        .child(
            text(title.as_str())
                .font(LABEL)
                .color(p.ink)
                .truncate()
                .help_when_truncated(&title),
        )
        .child(
            text(detail.as_str())
                .font(SMALL)
                .color(color)
                .truncate()
                .help_when_truncated(&detail),
        )
        .on_press(move |s: &mut State| s.toggle_row(id));
    let mut actions = row().key(format!("actions-{id}")).gap(1.).items_center();
    if let Some(out) = item.output() {
        thumb = thumb
            .drag_out(move |s: &State| payload(s, &[id]).ok())
            .on_drag_start(move |s: &mut State, _| s.exported = vec![id])
            .on_drag_end(drag_end);
        content = content
            .cursor(Cursor::Grab)
            .help(format!("{} · Drag this file", out.info))
            .drag_out(move |s: &State| payload(s, &[id]).ok())
            .on_drag_start(move |s: &mut State, _| s.exported = vec![id])
            .on_drag_end(drag_end);
        actions = actions.child(
            tool(format!("copy-{id}"), "Copy this file", COPY, p)
                .on_press(move |s: &mut State, tx: &mut Tx| s.copy(Some(id), None, tx)),
        );
    } else if matches!(item.phase, Phase::Failed(_)) {
        actions = actions.child(
            button(format!("retry-{id}"), "Retry", p)
                .h(28.)
                .px(5.)
                .child(text("Retry").font(SMALL).color(p.accent))
                .on_press(move |s: &mut State, tx: &mut Tx| s.edit_file(id, tx)),
        );
    }
    actions = actions.child(
        tool(
            format!("more-{id}"),
            "Settings, retry, pin and save",
            MORE,
            p,
        )
        .on_press(move |s: &mut State, tx: &mut Tx| s.row_menu(id, format!("more-{id}"), tx)),
    );
    let remove = if item.pending() {
        button(format!("cancel-{id}"), "Cancel", p)
            .h(28.)
            .px(4.)
            .child(glyph(STOP, p.accent))
            .gap(3.)
            .child(text("Cancel").font(SMALL).color(p.accent))
    } else {
        tool(format!("remove-{id}"), "Remove from tray", CLOSE, p)
    };
    row()
        .key(format!("item-{id}"))
        .w_full()
        .h(ROW)
        .min_h(ROW)
        .items_center()
        .gap(10.)
        .px(3.)
        .child(
            check(
                format!("select-{id}"),
                &format!("Select {title}"),
                item.selected,
                p,
            )
            .on_press(move |s: &mut State| s.toggle_row(id)),
        )
        .child(thumb)
        .child(content)
        .child(actions.child(remove.on_press(move |s: &mut State, tx: &mut Tx| s.remove(id, tx))))
        .on_secondary_press(move |s: &mut State, press: rune::PointerPress, tx| {
            s.row_menu(id, press, tx)
        })
}

fn controls(s: &State, p: &Palette) -> El {
    let count = s.queue.items.len();
    let selected = s.queue.selected().count();
    let ready = s.queue.ready().count();
    let pending = s.queue.items.iter().filter(|r| r.pending()).count();
    let limits = &s.settings.profile.limits;
    let bytes = s.queue.bytes();
    let problem = s.queue.check(&s.queue.ids(false), limits).err();
    let summary = if s.hovering {
        "Release to add files".into()
    } else if let Some((msg, _)) = &s.message {
        msg.clone()
    } else if selected == 0 {
        format!("{count} in tray  ·  Select to share")
    } else if s
        .queue
        .selected()
        .any(|r| matches!(r.phase, Phase::Failed(_)))
    {
        format!("{ready} of {selected} ready  ·  Review errors")
    } else if selected != ready && ready == 0 && s.queue.held() > 0 {
        format!("{selected} selected  ·  Waiting")
    } else if selected != ready {
        format!("{ready} of {selected} ready  ·  {}", limits.display(bytes))
    } else if let Some(msg) = &problem {
        format!("{}  ·  {msg}", limits.display(bytes))
    } else if limits.combined() > 0 {
        format!(
            "{ready} ready  ·  {} of {}",
            limits.display(bytes),
            limits.display(limits.combined())
        )
    } else {
        format!("{ready} selected  ·  {} total", limits.display(bytes))
    };
    let mut bar = row()
        .w_full()
        .h(42.)
        .px(3.)
        .items_center()
        .gap(8.)
        .child(
            check(
                "select-all".into(),
                "Select all or none",
                selected == count,
                p,
            )
            .on_press(State::select_all),
        )
        .child(
            text(summary.as_str())
                .grow(1.)
                .shrink()
                .truncate()
                .help_when_truncated(&summary)
                .role("status")
                .font(LABEL)
                .color(if problem.is_some() && ready > 0 && ready == selected {
                    p.accent
                } else {
                    p.ink
                }),
        );
    if pending > 0 {
        bar = bar.child(
            button("cancel-all", "Cancel all", p)
                .h(28.)
                .px(4.)
                .child(text("Cancel all").font(SMALL).color(p.accent))
                .on_press(State::cancel_all),
        );
    }
    bar.child(
        tool("batch", "Selection, fit and clipboard actions", MORE, p).on_press(State::batch_menu),
    )
    .child(tool("clear", "Clear unpinned items · ⌘Z to undo", TRASH, p).on_press(State::clear))
}

fn switch(key: &'static str, label: &'static str, enabled: bool, p: &Palette) -> El {
    row()
        .key(key)
        .role("switch")
        .checked(enabled)
        .label(label)
        .focusable(true)
        .items_center()
        .gap(7.)
        .cursor(Cursor::Pointer)
        .child(
            el().size(30., 18.)
                .radius(9.)
                .fill(if enabled {
                    p.button
                } else {
                    p.muted.alpha(0.48)
                })
                .child(
                    el().key("knob")
                        .absolute(if enabled { 14. } else { 2. }, 2.)
                        .size(14., 14.)
                        .radius(7.)
                        .fill(Color::WHITE)
                        .motion(rune::tok::motion::SNAPPY),
                ),
        )
}

fn compression(s: &State, p: &Palette) -> El {
    let toggle = switch("pause", "Auto-compress", s.settings.automatic, p)
        .child(text("Auto-compress").font(LABEL).color(p.ink))
        .help("Off holds new files until you press Compress")
        .on_press(State::toggle_pause);
    let mut bar = row()
        .w_full()
        .h(42.)
        .items_center()
        .gap(6.)
        .child(toggle)
        .child(el().grow(1.));
    let limits = &s.settings.profile.limits;
    let display = |bytes| {
        if !limits.binary && bytes % 1_000_000usize == 0 {
            format!("{} MB", bytes / 1_000_000usize)
        } else {
            limits.display(bytes)
        }
    };
    let label = if limits.combined() > 0 && limits.each() > 0 {
        "Both limits".into()
    } else if limits.combined() > 0 {
        format!("{} total", display(limits.combined()))
    } else if limits.each() > 0 {
        format!("{} each", display(limits.each()))
    } else {
        "No limit".into()
    };

    bar = bar.child(
        button("limits", "Optional size limit", p)
            .h(28.)
            .px(8.)
            .fill(p.soft)
            .child(
                text(label)
                    .max_w(129.)
                    .truncate()
                    .font(SMALL)
                    .color(p.accent),
            )
            .help("Optional limit for the selection or each file")
            .on_press(State::limit_menu),
    );
    bar = bar.child(
        preferences::picker("quality", "Compression mode", s.settings.quality.label(), p)
            .help(
                "Smart adapts to content. Lossless keeps original quality. Aggressive favors size.",
            )
            .on_press(State::quality_menu),
    );
    bar
}

fn footer(s: &State, p: &Palette) -> El {
    let held = s.queue.held();
    let ready = s.queue.ready().count();
    let selected = s.queue.selected().count();
    let ids = s.queue.ids(false);
    let fits = s.queue.check(&ids, &s.settings.profile.limits).is_ok();
    let paused = s
        .clipboard_pause
        .is_some_and(|t| t > std::time::Instant::now());
    let mut bar = row()
        .key("tray-footer")
        .h(60.)
        .w_full()
        .gap(6.)
        .items_center()
        .child(
            switch(
                "collect",
                "Collect clipboard",
                s.settings.collect && !paused,
                p,
            )
            .child(
                text(if paused {
                    "Paused"
                } else {
                    "Collect clipboard"
                })
                .font(SMALL)
                .color(p.ink),
            )
            .on_press(|s: &mut State, tx: &mut Tx| {
                if s.clipboard_pause.take().is_none() {
                    s.toggle_collection(tx);
                }
            }),
        )
        .child(el().grow(1.));
    if selected > 0
        && !fits
        && ready == selected
        && ((s.settings.profile.limits.max_files > 0
            && selected > s.settings.profile.limits.max_files)
            || s.queue.ready().any(|r| {
                r.output().is_some_and(|o| {
                    !s.settings
                        .profile
                        .limits
                        .accepts(&crate::job::extension(&o.path))
                })
            }))
    {
        bar = bar.child(
            button("review-limits", "Review destination", p)
                .h(32.)
                .px(10.)
                .fill(p.soft)
                .child(text("Review limits").font(LABEL).color(p.accent))
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.edit_page(crate::editor::Page::Limits, tx)
                }),
        );
    } else if selected > 0 && !fits && ready == selected {
        bar = bar.child(
            button("fit", "Fit selection to limits", p)
                .h(32.)
                .px(11.)
                .fill(p.soft)
                .child(text("Fit to limit").font(LABEL).color(p.accent))
                .on_press(State::fit_selection),
        );
    } else if ready > 0 {
        let label = if fits {
            format!("Drag {ready} to chat")
        } else {
            format!("Drag {ready} now")
        };
        let files = s.queue.ids(!fits);
        if s.queue.check(&files, &s.settings.profile.limits).is_ok() {
            let sent = files.clone();
            bar = bar.child(
                button("drag-all", &label, p)
                    .h(33.)
                    .px(10.)
                    .fill(p.soft)
                    .gap(4.)
                    .cursor(Cursor::Grab)
                    .hover_scale(1.035)
                    .press_scale(0.94)
                    .help("Drag these files, or drag the floating icon. Option-drag moves it.")
                    .child(glyph(GRIP, p.accent).group_scale(1.22))
                    .child(text(label).font(LABEL).color(p.accent))
                    .drag_out(move |s: &State| payload(s, &files).ok())
                    .on_drag_start(move |s: &mut State, _| s.exported = sent.clone())
                    .on_drag_end(drag_end),
            );
        }
        if fits {
            bar = bar.child(
                button("copy-all", "Copy selected files", p)
                    .h(33.)
                    .px(10.)
                    .gap(5.)
                    .fill(p.button)
                    .hover(p.button.mix(Color::WHITE, 0.14))
                    .child(glyph(COPY, Color::WHITE).group_scale(1.12))
                    .child(text("Copy").font(LABEL).color(Color::WHITE))
                    .on_press(|s: &mut State, tx: &mut Tx| s.copy(None, None, tx)),
            );
        }
    } else if held == 0 && s.queue.can_restore() {
        bar = bar.child(
            button("undo", "Undo clear", p)
                .h(29.)
                .px(8.)
                .child(text("Undo remove  ⌘Z").font(SMALL).color(p.accent))
                .on_press(State::restore),
        );
    }
    if held > 0 {
        bar = bar.child(
            button("compress", "Compress waiting files", p)
                .h(33.)
                .px(9.)
                .fill(p.button)
                .hover(p.button.mix(Color::WHITE, 0.12))
                .child(
                    text(format!("Compress {held}"))
                        .font(LABEL)
                        .color(Color::WHITE),
                )
                .on_press(State::compress_now),
        );
    }
    bar
}

fn recovery(s: &State, p: &Palette) -> El {
    row()
        .h(39.)
        .w_full()
        .gap(6.)
        .items_center()
        .child(
            text(format!("{} interrupted jobs", s.recovering.len()))
                .grow(1.)
                .font(LABEL)
                .color(p.ink),
        )
        .child(
            button("resume", "Restore pending files", p)
                .px(8.)
                .h(28.)
                .fill(p.soft)
                .child(text("Restore").font(LABEL).color(p.accent))
                .on_press(|s: &mut State, tx: &mut Tx| s.recover(true, tx)),
        )
        .child(
            tool("dismiss-recovery", "Discard recovery list", CLOSE, p)
                .on_press(|s: &mut State, tx: &mut Tx| s.recover(false, tx)),
        )
}

// A resize requested during a frame takes effect on the next one. Pin the
// real floating icon to the physical resize anchor for BOTH viewport sizes.
fn compact(scene: El, s: &State, opacity: f32, scale: f32) -> El {
    scene.key("compact").w_full().h_full().child(
        floating(s)
            .pin(None, Some(0.), Some(0.), None)
            .motion(rune::Spring::NONE)
            .opacity(opacity)
            .scale(scale),
    )
}

fn closing(s: &State, content: El, exit: &crate::visibility::Exit, (w, h): (f32, f32)) -> El {
    let t = exit.progress;
    let smooth = |v: f32| {
        let x = v.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    let mini = exit.destination == crate::visibility::Destination::Drop;
    let mut scene = el().w_full().h_full();
    let join = if s.expanded {
        let end = if mini { 0.8 } else { 0.56 };
        let k = smooth(t / end);
        let panel_alpha = 1. - smooth((k - 0.20) / 0.75);
        if panel_alpha > 0. {
            scene = scene.child(
                content
                    .origin(
                        1. - DROP_SIZE.0 * 0.5 / w.max(1.),
                        DROP_SIZE.1 * 0.5 / h.max(1.),
                    )
                    .scale(1. - k * 0.91)
                    .opacity(panel_alpha),
            );
        }
        smooth((k - 0.37) / 0.60)
    } else {
        1.
    };
    let shield = el()
        .absolute(0., 0.)
        .size(w, h)
        .on_press(|_: &mut State| {});
    if mini {
        // Settle before resizing. The final frames already have the same
        // artwork, count and status indicator as the interactive drop.
        let swell = (smooth((t - 0.32) / 0.32) - smooth((t - 0.64) / 0.2)) * 0.055;
        return compact(scene, s, join, 0.72 + 0.28 * join + swell).child(shield);
    }

    // Hiding continues upward past the resting drop.
    let local = if s.expanded {
        ((t - 0.39) / 0.61).max(0.)
    } else {
        t
    };
    let rise = ((local - 0.32) / 0.68).clamp(0., 1.);
    let swell = smooth(local / 0.32) * (1. - smooth(rise / 0.6));
    let scale = (0.48 + 0.52 * join) * (1. + 0.125 * swell) * (1. - 0.91 * smooth(rise));
    let fade = 1. - smooth((rise - 0.65) / 0.35);
    let mut bloom = el()
        .key("bloom")
        .absolute(w - 76., 0.)
        .size(76., 76.)
        .center();
    if rise > 0. {
        for (x, y, diameter, delay) in [(34., 51., 8., 0.), (44., 57., 5., 0.16)] {
            let pull = ((rise - delay) / (1. - delay)).clamp(0., 1.);
            bloom = bloom.child(
                el().absolute(x - diameter / 2., y - diameter / 2.)
                    .size(diameter, diameter)
                    .radius(diameter / 2.)
                    .fill(Color::srgb(0xff7c27))
                    .offset(0., -47. * pull * pull)
                    .scale(1. - 0.78 * pull)
                    .opacity(fade * smooth(pull / 0.2)),
            );
        }
    }
    bloom = bloom.child(
        drop_image(s, 67.)
            .key("liquid-exit")
            .scale(scale)
            .offset(0., 2. * swell - 39. * rise * rise)
            .opacity(join * fade),
    );
    scene.key("closing").child(bloom).child(shield)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.liquid.reduced.set(cx.system_reduced_motion());
    cx.reduced_motion(s.liquid.reduced.get() || !s.settings.motion);
    if s.visibility.hidden {
        return el().key("hidden");
    }
    let p = Palette::new(cx.system_dark());
    let root = if !s.expanded {
        compact(el(), s, 1., 1.)
    } else if let Some(editor) = &s.editor {
        preferences::view(s, editor, &p)
    } else if let Some(preview) = &s.preview_view {
        let mut content = el().key("review-content").w_full().grow(1.);
        if s.visibility.exit.is_none() {
            content = content.native_view(preview);
        }
        col()
            .key("review")
            .w_full()
            .h_full()
            .radius(21.)
            .fill(p.bg)
            .border(1., p.line)
            .px(14.)
            .pb(12.)
            .child(header(s, &p))
            .child(content)
    } else {
        let mut tray = col()
            .key("tray")
            .w_full()
            .h_full()
            .px(14.)
            .radius(21.)
            .fill(p.bg)
            .border(
                if s.hovering { 2. } else { 1. },
                if s.hovering { p.accent } else { p.line },
            )
            .clip_rounded(21.)
            .child(header(s, &p))
            .child(el().h(1.).w_full().fill(p.line))
            .child(compression(s, &p));
        if !s.recovering.is_empty() {
            tray = tray.child(recovery(s, &p));
        }
        if s.queue.items.is_empty() {
            tray = tray.child(empty(s, &p));
        } else {
            let list = col()
                .key("items")
                .w_full()
                .h(ROW * s.queue.items.len().min(5) as f32)
                .scroll(ScrollSpec::stick_bottom())
                .children(
                    s.queue
                        .items
                        .iter()
                        .map(|item| entry(item, &p, s.liquid.phase)),
                );
            tray = tray
                .child(controls(s, &p))
                .child(list)
                .child(el().h(1.).w_full().fill(p.line));
        }
        let limit = s.settings.profile.limits.combined();
        if s.queue.running() {
            let width = WIDTH - 28.;
            let mut track = el()
                .key("batch-progress")
                .w_full()
                .h(3.)
                .radius(1.5)
                .fill(p.line)
                .clip_rounded(1.5);
            let slide = s.liquid.phase / std::f32::consts::TAU * 24.;
            for i in -1..19 {
                track = track.child(
                    el().absolute(i as f32 * 24. + slide, 0.)
                        .size(16., 3.)
                        .radius(1.5)
                        .fill(p.accent),
                );
            }
            tray = tray.child(track.w(width));
        } else if limit > 0 && !s.queue.items.is_empty() {
            let ratio = s.queue.bytes() as f32 / limit as f32;
            let fill = if ratio > 1. {
                p.accent
            } else {
                Color::srgb(if cx.system_dark() { 0x81dac0 } else { 0x116b54 })
            };
            tray = tray.child(
                el().w_full().h(3.).radius(1.5).fill(p.line).child(
                    el().w((WIDTH - 28.) * ratio.min(1.))
                        .h(3.)
                        .radius(1.5)
                        .fill(fill),
                ),
            );
        }
        tray.child(footer(s, &p))
    };
    let root = if let Some(exit) = &s.visibility.exit {
        closing(s, root, exit, cx.window_size())
    } else {
        root
    };
    root.on_drop_hover(|s: &mut State, over, _| {
        s.hovering = over;
        s.liquid.kick(if over { 1. } else { 0.55 });
    })
    .on_drop_files(|s: &mut State, files, tx| s.drop_files(files, tx))
}
