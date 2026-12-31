// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Response, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static DARK: AtomicBool = AtomicBool::new(false);
pub const YELLOW: Color32 = Color32::from_rgb(250, 204, 21);
pub const DARK_INK: Color32 = Color32::from_rgb(37, 37, 46);

fn pick(light: (u8, u8, u8), dark: (u8, u8, u8)) -> Color32 {
    let (r, g, b) = if DARK.load(Relaxed) { dark } else { light };
    Color32::from_rgb(r, g, b)
}

pub fn page() -> Color32 {
    pick((255, 254, 250), (23, 24, 29))
}

pub fn card() -> Color32 {
    pick((255, 255, 255), (31, 32, 39))
}

pub fn ink() -> Color32 {
    pick((37, 37, 46), (244, 242, 234))
}

pub fn soft_ink() -> Color32 {
    pick((102, 100, 92), (171, 169, 159))
}

pub fn faint() -> Color32 {
    pick((139, 136, 125), (134, 132, 124))
}

pub fn line() -> Color32 {
    pick((233, 228, 211), (46, 47, 52))
}

pub fn edge() -> Color32 {
    pick((207, 201, 182), (74, 76, 86))
}

pub fn tint() -> Color32 {
    pick((253, 246, 216), (58, 53, 33))
}

pub fn groove() -> Color32 {
    pick((236, 231, 214), (42, 44, 52))
}

pub fn chosen() -> Color32 {
    pick((253, 236, 160), (96, 82, 24))
}

pub fn green() -> Color32 {
    pick((31, 157, 85), (74, 190, 122))
}

pub fn red() -> Color32 {
    pick((185, 40, 40), (248, 113, 113))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let usual = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut heavy = usual.clone();
    let mut plain = usual;
    for (name, file) in [("thai", "LeelawUI.ttf"), ("segoe", "segoeui.ttf"), ("semi", "seguisb.ttf")] {
        let Ok(b) = std::fs::read(dir.join(file)) else { continue };
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
        match name {
            "semi" => heavy.insert(0, name.into()),
            "segoe" => {
                plain.insert(0, name.into());
                heavy.insert(0, name.into());
            }
            _ => {
                plain.push(name.into());
                heavy.push(name.into());
            }
        }
    }
    fonts.families.insert(FontFamily::Proportional, plain);
    fonts.families.insert(FontFamily::Name("bold".into()), heavy);
    ctx.set_fonts(fonts);
    paint(ctx, false);
}

pub fn paint(ctx: &egui::Context, dark: bool) {
    DARK.store(dark, Relaxed);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light }));
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::{Body, Button, Small};
        s.text_styles.insert(Body, FontId::proportional(17.0));
        s.text_styles.insert(Button, FontId::proportional(17.0));
        s.text_styles.insert(Small, FontId::proportional(15.0));
        s.spacing.item_spacing = vec2(10.0, 6.0);
        s.spacing.interact_size.y = 44.0;
        s.spacing.button_padding = vec2(13.0, 9.0);
        let v = &mut s.visuals;
        v.panel_fill = page();
        v.window_fill = page();
        v.extreme_bg_color = card();
        v.text_edit_bg_color = Some(card());
        v.selection.bg_fill = chosen();
        v.selection.stroke = Stroke::new(1.5, Color32::from_rgb(201, 154, 6));
        v.weak_text_color = Some(faint());
        v.widgets.noninteractive.fg_stroke.color = ink();
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, line());
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(6);
            w.fg_stroke.color = ink();
            w.bg_stroke = Stroke::new(1.0, edge());
            w.weak_bg_fill = card();
            w.bg_fill = card();
            w.expansion = 0.0;
        }
        v.widgets.hovered.weak_bg_fill = tint();
    });
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(26.0)));
}

pub fn soft(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(soft_ink()).size(15.5));
}

pub fn bad(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(red()).size(15.5));
}

pub fn rule(ui: &mut Ui) {
    ui.add_space(14.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, line());
    ui.add_space(14.0);
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(14.0, 24.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 5.5, color);
}

fn plate(ui: &mut Ui, text: &str, on: bool, main: bool) -> Response {
    let font = if main { bold(17.0) } else { FontId::proportional(17.0) };
    let words_in = match (on, main) {
        (true, true) => DARK_INK,
        (true, false) => ink(),
        _ => faint(),
    };
    let words = ui.painter().layout_no_wrap(text.into(), font, words_in);
    let size = vec2(words.size().x + 44.0, 44.0);
    let (r, a) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    let fill = match (main, on, a.hovered()) {
        (true, true, false) => YELLOW,
        (true, true, true) => Color32::from_rgb(238, 190, 8),
        (true, false, _) => groove(),
        (false, true, true) => tint(),
        _ => card(),
    };
    let rim = if a.has_focus() { Stroke::new(2.0, ink()) } else if main { Stroke::NONE } else { Stroke::new(1.0, edge()) };
    ui.painter().rect(r, 6.0, fill, rim, egui::StrokeKind::Inside);
    ui.painter().galley(r.center() - words.size() / 2.0, words, words_in);
    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, text));
    if on { a.on_hover_cursor(egui::CursorIcon::PointingHand) } else { a }
}

pub fn go(ui: &mut Ui, text: &str, on: bool) -> bool {
    plate(ui, text, on, true).clicked()
}

pub fn side(ui: &mut Ui, text: &str, on: bool) -> bool {
    plate(ui, text, on, false).clicked()
}

pub fn tick(ui: &mut Ui, on: &mut bool, text: &str) -> bool {
    let words = ui.painter().layout(text.into(), FontId::proportional(17.0), ink(), ui.available_width() - 34.0);
    let (r, a) = ui.allocate_exact_size(vec2(words.size().x + 36.0, words.size().y.max(24.0) + 8.0), Sense::click());
    if a.clicked() {
        *on = !*on;
    }
    let b = egui::Rect::from_min_size(r.min + vec2(1.0, 5.0), Vec2::splat(22.0));
    let rim = if a.has_focus() { Stroke::new(2.0, ink()) } else if *on { Stroke::new(1.5, Color32::from_rgb(201, 154, 6)) } else { Stroke::new(1.5, faint()) };
    ui.painter().rect(b, 4.0, if *on { YELLOW } else { card() }, rim, egui::StrokeKind::Inside);
    if *on {
        let p = |x: f32, y: f32| pos2(b.min.x + x, b.min.y + y);
        ui.painter().line(vec![p(5.5, 11.5), p(9.5, 15.5), p(16.5, 7.0)], Stroke::new(2.5, DARK_INK));
    }
    ui.painter().galley(pos2(b.max.x + 12.0, r.min.y + 4.0), words, ink());
    let now = *on;
    a.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, now, text));
    a.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn bar(ui: &mut Ui, text: &str, part: Option<f32>) {
    ui.horizontal(|ui| {
        ui.label(text);
        if let Some(p) = part {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(format!("{:.0}%", p * 100.0)));
        }
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
    ui.painter().rect_filled(r, 6.0, groove());
    let (from, to) = match part {
        Some(p) => (0.0, p.max(0.02)),
        None => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
            let t = (ui.input(|i| i.time) * 0.5).fract() as f32 * 1.3 - 0.3;
            (t.max(0.0), (t + 0.3).min(1.0))
        }
    };
    let inner = egui::Rect::from_min_max(pos2(r.min.x + r.width() * from, r.min.y), pos2(r.min.x + r.width() * to, r.max.y));
    ui.painter().rect_filled(inner, 6.0, YELLOW);
}
