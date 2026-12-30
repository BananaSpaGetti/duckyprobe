use crate::look;
use eframe::egui::{self, Color32, FontId, Rect, Sense, Ui, pos2, vec2};

pub const HIGH: f32 = 38.0;

pub fn show(ui: &mut Ui, area: Rect, tag: &str) -> bool {
    let p = ui.painter().clone();
    p.rect_filled(area, 0.0, Color32::from_rgb(253, 246, 216));
    p.hline(area.x_range(), area.max.y - 0.5, egui::Stroke::new(1.0, look::LINE));
    let words = p.layout_no_wrap("Update".into(), look::bold(14.0), look::INK);
    let r = Rect::from_min_max(pos2(area.max.x - words.size().x - 44.0, area.min.y + 5.0), pos2(area.max.x - 14.0, area.max.y - 6.0));
    let a = ui.interact(r, ui.scope_id().with("update"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    p.rect_filled(r, 5.0, if a.hovered() { Color32::from_rgb(238, 190, 8) } else { look::YELLOW });
    p.galley(r.center() - words.size() / 2.0, words, look::INK);
    let news = format!("DuckyProbe {} is ready", tag.trim_start_matches('v'));
    p.text(r.left_center() - vec2(12.0, 0.0), egui::Align2::RIGHT_CENTER, news, FontId::proportional(14.0), look::INK);
    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Update to {tag}")));
    a.clicked()
}
