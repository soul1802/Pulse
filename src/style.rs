use crate::sensors::{Frame as Sample, GB, MB};
use eframe::egui::*;
use std::collections::VecDeque;

pub const BG: Color32 = Color32::from_rgb(17, 20, 23);
pub const PANEL: Color32 = Color32::from_rgb(25, 29, 33);
pub const EDGE: Color32 = Color32::from_rgb(43, 50, 56);
pub const ROW: Color32 = Color32::from_rgb(35, 42, 47);
pub const FG: Color32 = Color32::from_rgb(241, 244, 246);
pub const SUB: Color32 = Color32::from_rgb(174, 184, 193);
pub const MUTED: Color32 = Color32::from_rgb(142, 156, 167);
pub const MINT: Color32 = Color32::from_rgb(121, 222, 184);
pub const BLUE: Color32 = Color32::from_rgb(118, 183, 255);
pub const PURPLE: Color32 = Color32::from_rgb(185, 160, 250);
pub const AMBER: Color32 = Color32::from_rgb(244, 189, 102);
pub const TEAL: Color32 = Color32::from_rgb(28, 53, 48);
pub const DARK: Color32 = Color32::from_rgb(13, 35, 29);
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    for (name, file) in [
        ("book", "segoeui.ttf"),
        ("bold", "seguisb.ttf"),
        ("icons", "SegoeIcons.ttf"),
    ] {
        let family = FontFamily::Name(name.into());
        let mut fallback = fonts.families[&FontFamily::Proportional].clone();
        let bytes = std::fs::read(format!(r"{dir}\Fonts\{file}")).or_else(|e| {
            if name == "icons" {
                std::fs::read(format!(r"{dir}\Fonts\segmdl2.ttf"))
            } else {
                Err(e)
            }
        });
        if let Ok(bytes) = bytes {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            fallback.insert(0, name.into());
        }
        fonts.families.insert(family, fallback.clone());
        if name == "book" {
            fonts.families.insert(FontFamily::Proportional, fallback);
        }
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::dark();
    let v = &mut style.visuals;
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0_f32, EDGE);
    v.extreme_bg_color = BG;
    v.selection.bg_fill = TEAL;
    v.selection.stroke = Stroke::new(1.0_f32, MINT);
    v.override_text_color = Some(FG);
    v.widgets.hovered.bg_fill = ROW;
    v.widgets.inactive.bg_fill = PANEL;
    v.widgets.active.bg_fill = TEAL;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MINT);
    style.spacing.scroll = style::ScrollStyle::thin();
    style.spacing.scroll.bar_width = 7.;
    style.spacing.item_spacing = vec2(0., 0.);
    style.interaction.tooltip_delay = 0.15;
    ctx.set_style(style);
}
pub fn font(px: f32, bold: bool) -> FontId {
    FontId::new(
        px,
        FontFamily::Name(if bold { "bold" } else { "book" }.into()),
    )
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn block(ui: &Ui, r: Rect, rad: u8, color: Color32) {
    ui.painter().rect_filled(r, rad, color);
}
pub fn panel(ui: &Ui, r: Rect) {
    ui.painter()
        .rect(r, 9, PANEL, Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
}
pub fn line(ui: &Ui, x: f32, y: f32, xx: f32, yy: f32, c: Color32) {
    ui.painter()
        .line_segment([pos2(x, y), pos2(xx, yy)], Stroke::new(1.0_f32, c));
}
pub fn dot(ui: &Ui, x: f32, y: f32, rad: f32, c: Color32) {
    ui.painter().circle_filled(pos2(x, y), rad, c);
}
pub fn ico(ui: &Ui, x: f32, y: f32, g: &str, size: f32, c: Color32) {
    ui.painter().text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        g,
        FontId::new(size, FontFamily::Name("icons".into())),
        c,
    );
}
pub fn text(ui: &Ui, x: f32, y: f32, t: &str, sz: f32, c: Color32, bold: bool) -> Rect {
    ui.painter()
        .text(pos2(x, y), Align2::LEFT_CENTER, t, font(sz, bold), c)
}
pub fn end(ui: &Ui, x: f32, y: f32, t: &str, sz: f32, c: Color32, bold: bool) -> Rect {
    ui.painter()
        .text(pos2(x, y), Align2::RIGHT_CENTER, t, font(sz, bold), c)
}
pub fn center(ui: &Ui, x: f32, y: f32, t: &str, sz: f32, c: Color32, bold: bool) {
    ui.painter()
        .text(pos2(x, y), Align2::CENTER_CENTER, t, font(sz, bold), c);
}
pub fn fit(ui: &Ui, pos: Pos2, width: f32, t: &str, size: f32, c: Color32, bold: bool) {
    let Pos2 { x, y } = pos;
    if width <= 1. {
        return;
    }
    let mut job = eframe::egui::text::LayoutJob::simple_singleline(
        t.replace(['\r', '\n'], " "),
        font(size, bold),
        c,
    );
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(pos2(x, y - galley.size().y * 0.5), galley, c);
}
pub fn multi(ui: &Ui, origin: Pos2, width: f32, t: &str, size: f32, c: Color32, max: usize) -> f32 {
    let mut job = eframe::egui::text::LayoutJob::simple(t.into(), font(size, false), c, width);
    job.wrap.max_rows = max;
    let galley = ui.painter().layout_job(job);
    let h = galley.size().y;
    ui.painter().galley(origin, galley, c);
    h
}
pub fn hit(ui: &Ui, r: Rect, id: impl std::hash::Hash) -> Response {
    ui.interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
pub fn pill(ui: &Ui, x: f32, y: f32, t: &str, c: Color32) -> f32 {
    let gal = ui.painter().layout_no_wrap(t.into(), font(12., true), c);
    let w = gal.size().x + 18.;
    block(ui, rect(x - w, y - 11., w, 22.), 5, c.gamma_multiply(0.11));
    ui.painter()
        .galley(pos2(x - w + 9., y - gal.size().y * 0.5), gal, c);
    w
}
pub fn action(ui: &Ui, r: Rect, id: &str, label: &str, mode: u8) -> bool {
    let response = hit(ui, r, id);
    let over = response.hovered() || response.has_focus();
    let (fill, stroke, fg) = match mode {
        1 => (TEAL, MINT, MINT),
        2 => (
            if over {
                Color32::from_rgb(156, 233, 200)
            } else {
                MINT
            },
            MINT,
            DARK,
        ),
        _ => (
            if over { ROW } else { PANEL },
            if over { MINT } else { EDGE },
            if over { FG } else { SUB },
        ),
    };
    ui.painter()
        .rect(r, 5, fill, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    center(ui, r.center().x, r.center().y, label, 13., fg, mode > 0);
    response.clicked()
}
pub fn bar(ui: &Ui, r: Rect, ratio: f64, c: Color32) {
    block(ui, r, 4, Color32::from_rgb(49, 56, 62));
    if ratio > 0. {
        block(
            ui,
            rect(
                r.left(),
                r.top(),
                r.width() * ratio.min(1.) as f32,
                r.height(),
            ),
            4,
            c,
        );
    }
}
pub fn icon_title(ui: &Ui, x: f32, y: f32, icon: &str, title: &str, color: Color32) {
    ico(ui, x + 10., y, icon, 18., color);
    text(ui, x + 30., y, title, 16., FG, true);
}
pub fn value(v: f64, places: usize, suffix: &str) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    format!("{v:.places$}{suffix}").replace('.', ",")
}
pub fn percent(v: f64) -> String {
    value(v, 1, " %")
}
pub fn gb(v: f64) -> String {
    value(v / GB, 1, " ГБ")
}
pub fn memory(v: f64) -> String {
    if v >= GB {
        gb(v)
    } else {
        value(v / MB, 0, " МБ")
    }
}
pub fn rate(v: f64) -> String {
    if v >= GB {
        value(v / GB, 2, " ГБ/с")
    } else if v >= MB {
        value(v / MB, 1, " МБ/с")
    } else if v >= 1024. {
        value(v / 1024., 0, " КБ/с")
    } else {
        value(v, 0, " Б/с")
    }
}
pub fn pair(a: f64, b: f64) -> String {
    if a.is_nan() || b.is_nan() {
        "—".into()
    } else {
        format!("{} / {}", value(a / GB, 1, ""), gb(b))
    }
}
pub fn dur(up: u64) -> String {
    let days = if up >= 86400 {
        format!("{} д  ", up / 86400)
    } else {
        String::new()
    };
    format!("{days}{} ч {:02} мин", up / 3600 % 24, up / 60 % 60)
}

pub type Metric = fn(&Sample) -> f64;
pub fn graph(
    ui: &Ui,
    r: Rect,
    hist: &VecDeque<Sample>,
    range: f32,
    lines: &[(Metric, Color32, &str)],
    automatic: bool,
) {
    if r.width() < 1. || r.height() < 1. {
        return;
    }
    let muted = Color32::from_rgb(37, 44, 49);
    for j in 0..=4 {
        let y = r.bottom() - r.height() * j as f32 / 4.;
        line(ui, r.left(), y, r.right(), y, muted);
    }
    for j in 1..6 {
        let x = r.left() + r.width() * j as f32 / 6.;
        line(ui, x, r.top(), x, r.bottom(), muted);
    }
    let Some(last) = hist.back() else { return };
    let recent = hist
        .iter()
        .rev()
        .take_while(|p| last.time.duration_since(p.time).as_secs_f32() <= range)
        .collect::<Vec<_>>();
    let actual = recent
        .last()
        .map(|p| last.time.duration_since(p.time).as_secs_f32())
        .unwrap_or_default();
    let span = actual.max(10.).min(range);
    let max = if automatic {
        recent
            .iter()
            .flat_map(|p| lines.iter().map(|(f, _, _)| f(p)))
            .fold(1024f64, f64::max)
            * 1.12
    } else {
        100.
    };
    let x =
        |p: &Sample| r.right() - last.time.duration_since(p.time).as_secs_f32() / span * r.width();
    let paint = ui.painter_at(r.expand(4.));
    for (f, c, _) in lines {
        let mut mesh = Mesh::default();
        let mut points = vec![];
        let mut prev_x = f32::INFINITY;
        let mut prev_time = None;
        for (index, p) in recent.iter().enumerate() {
            let v = f(p);
            let broken = prev_time
                .is_some_and(|t: std::time::Instant| t.duration_since(p.time).as_secs_f32() > 3.);
            if broken || !v.is_finite() {
                if points.len() > 1 {
                    paint.add(Shape::line(
                        std::mem::take(&mut points),
                        Stroke::new(1.9_f32, *c),
                    ));
                }
                points.clear();
                prev_time = None;
                if !v.is_finite() {
                    continue;
                }
            }
            if prev_x - x(p) < 0.6 {
                continue;
            }
            prev_x = x(p);
            prev_time = Some(p.time);
            let point = pos2(
                x(p),
                r.bottom() - r.height() * (v / max).clamp(0., 1.) as f32,
            );
            let n = mesh.vertices.len() as u32;
            mesh.colored_vertex(point, c.gamma_multiply(0.23));
            mesh.colored_vertex(pos2(point.x, r.bottom()), c.gamma_multiply(0.015));
            if !points.is_empty() {
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n, n - 1, n + 1);
            }
            points.push(point);
            if index == 0 {
                paint.circle_filled(point, 4.7, c.gamma_multiply(0.25));
                paint.circle_filled(point, 2.7, *c);
            }
        }
        paint.add(Shape::mesh(mesh));
        if points.len() > 1 {
            paint.add(Shape::line(points, Stroke::new(1.9_f32, *c)));
        }
    }
    if let Some(pos) = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|p| r.contains(*p))
    {
        if let Some(p) = recent
            .iter()
            .min_by(|a, b| (x(a) - pos.x).abs().total_cmp(&(x(b) - pos.x).abs()))
        {
            let xp = x(p);
            if (xp - pos.x).abs() > 16. {
                return;
            }
            line(ui, xp, r.top(), xp, r.bottom(), SUB);
            let mut label = p.stamp.clone();
            for (f, _, title) in lines {
                label.push_str(&format!(
                    "   {title} {}",
                    if automatic { rate(f(p)) } else { percent(f(p)) }
                ));
            }
            let width = ui
                .painter()
                .layout_no_wrap(label.clone(), font(12., true), FG)
                .size()
                .x
                + 18.;
            let l = (xp + 6.).min(r.right() - width + 4.).max(r.left() - 4.);
            let y = r.top() + 2.;
            block(ui, rect(l, y, width, 23.), 4, BG);
            text(ui, l + 9., y + 11., &label, 12., FG, true);
        }
    }
}
