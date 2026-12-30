use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Response, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

pub const PAGE: Color32 = Color32::from_rgb(255, 254, 250);
pub const INK: Color32 = Color32::from_rgb(37, 37, 46);
pub const SOFT: Color32 = Color32::from_rgb(102, 100, 92);
pub const YELLOW: Color32 = Color32::from_rgb(250, 204, 21);
pub const LINE: Color32 = Color32::from_rgb(233, 228, 211);
pub const EDGE: Color32 = Color32::from_rgb(207, 201, 182);
pub const GREEN: Color32 = Color32::from_rgb(31, 157, 85);
pub const RED: Color32 = Color32::from_rgb(185, 40, 40);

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
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::{Body, Button, Small};
        s.text_styles.insert(Body, FontId::proportional(17.0));
        s.text_styles.insert(Button, FontId::proportional(17.0));
        s.text_styles.insert(Small, FontId::proportional(15.0));
        s.spacing.item_spacing = vec2(10.0, 6.0);
        s.spacing.interact_size.y = 44.0;
        s.spacing.button_padding = vec2(13.0, 9.0);
        let v = &mut s.visuals;
        v.panel_fill = PAGE;
        v.window_fill = PAGE;
        v.extreme_bg_color = Color32::WHITE;
        v.text_edit_bg_color = Some(Color32::WHITE);
        v.selection.bg_fill = Color32::from_rgb(253, 236, 160);
        v.selection.stroke = Stroke::new(1.5, Color32::from_rgb(201, 154, 6));
        v.weak_text_color = Some(Color32::from_rgb(139, 136, 125));
        v.widgets.noninteractive.fg_stroke.color = INK;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(6);
            w.fg_stroke.color = INK;
            w.bg_stroke = Stroke::new(1.0, EDGE);
            w.weak_bg_fill = Color32::WHITE;
            w.bg_fill = Color32::WHITE;
            w.expansion = 0.0;
        }
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(253, 246, 216);
    });
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(26.0)));
}

pub fn soft(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(SOFT).size(15.5));
}

pub fn bad(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(RED).size(15.5));
}

pub fn rule(ui: &mut Ui) {
    ui.add_space(14.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, LINE);
    ui.add_space(14.0);
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(14.0, 24.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 5.5, color);
}

fn plate(ui: &mut Ui, text: &str, on: bool, main: bool) -> Response {
    let font = if main { bold(17.0) } else { FontId::proportional(17.0) };
    let ink = if on { INK } else { Color32::from_rgb(150, 147, 138) };
    let words = ui.painter().layout_no_wrap(text.into(), font, ink);
    let size = vec2(words.size().x + 44.0, 44.0);
    let (r, a) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    let fill = match (main, on, a.hovered()) {
        (true, true, false) => YELLOW,
        (true, true, true) => Color32::from_rgb(238, 190, 8),
        (true, false, _) => Color32::from_rgb(240, 234, 214),
        (false, true, true) => Color32::from_rgb(253, 246, 216),
        _ => Color32::WHITE,
    };
    let edge = if a.has_focus() { Stroke::new(2.0, INK) } else if main { Stroke::NONE } else { Stroke::new(1.0, EDGE) };
    ui.painter().rect(r, 6.0, fill, edge, egui::StrokeKind::Inside);
    ui.painter().galley(r.center() - words.size() / 2.0, words, ink);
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
    let words = ui.painter().layout(text.into(), FontId::proportional(17.0), INK, ui.available_width() - 34.0);
    let (r, a) = ui.allocate_exact_size(vec2(words.size().x + 36.0, words.size().y.max(24.0) + 8.0), Sense::click());
    if a.clicked() {
        *on = !*on;
    }
    let b = egui::Rect::from_min_size(r.min + vec2(1.0, 5.0), Vec2::splat(22.0));
    let edge = if a.has_focus() { Stroke::new(2.0, INK) } else if *on { Stroke::new(1.5, Color32::from_rgb(201, 154, 6)) } else { Stroke::new(1.5, Color32::from_rgb(139, 136, 125)) };
    ui.painter().rect(b, 4.0, if *on { YELLOW } else { Color32::WHITE }, edge, egui::StrokeKind::Inside);
    if *on {
        let p = |x: f32, y: f32| pos2(b.min.x + x, b.min.y + y);
        ui.painter().line(vec![p(5.5, 11.5), p(9.5, 15.5), p(16.5, 7.0)], Stroke::new(2.5, INK));
    }
    ui.painter().galley(pos2(b.max.x + 12.0, r.min.y + 4.0), words, INK);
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
    ui.painter().rect_filled(r, 6.0, Color32::from_rgb(236, 231, 214));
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
