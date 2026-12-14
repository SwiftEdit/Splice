use super::super::{Editor, Tool};
use egui::{CornerRadius, Rect, Stroke, Ui, Vec2};
use splice_ui::widgets::icon_button;
use splice_ui::{fonts, icons, theme};

pub fn show(e: &mut Editor, ui: &mut Ui, rect: Rect) {
    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::BG_HEADER);
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, theme::LINE));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(10.0, 4.0))), |ui| {
        // Narrow panels drop the title, then the zoom slider, so nothing overlaps.
        let w = rect.width();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if w > 740.0 {
                use crate::editor::rename::Rename;
                if e.is_renaming(Rename::Timeline) {
                    ui.label(egui::RichText::new(icons::TIMELINE).font(fonts::semibold(12.0)));
                    let (r, _) = ui.allocate_exact_size(egui::vec2(200.0, 20.0), egui::Sense::hover());
                    e.rename_field(ui, Rename::Timeline, r);
                } else {
                    // Double-click the name to rename the timeline.
                    let name = format!("{}  {}", icons::TIMELINE, e.project.timeline.name);
                    let tip = format!("{} (double-click to rename)", e.project.timeline.name);
                    let resp = ui.add(egui::Label::new(egui::RichText::new(name).font(fonts::semibold(12.0))).truncate().sense(egui::Sense::click())).on_hover_text(tip);
                    e.rename_on_double_click(&resp, Rename::Timeline);
                }
                ui.add_space(14.0);
            }
            if icon_button(ui, icons::POINTER, "Selection mode (A)", e.tool == Tool::Select).clicked() {
                e.tool = Tool::Select;
            }
            if icon_button(ui, icons::BLADE, "Blade edit mode (B)", e.tool == Tool::Blade).clicked() {
                e.tool = Tool::Blade;
            }
            ui.separator();
            if icon_button(ui, icons::MAGNET, "Snapping (N)", e.prefs.snapping).clicked() {
                e.prefs.snapping = !e.prefs.snapping;
            }
            if icon_button(ui, icons::LINK, "Linked selection", e.linked_selection).clicked() {
                e.linked_selection = !e.linked_selection;
            }
            ui.separator();
            if icon_button(ui, icons::UNDO, "Undo (Ctrl+Z)", false).clicked() {
                e.undo();
            }
            if icon_button(ui, icons::REDO, "Redo (Ctrl+Shift+Z)", false).clicked() {
                e.redo();
            }
            ui.separator();
            if icon_button(ui, icons::CUT_PAGE, "Split at playhead (Ctrl+B)", false).clicked() {
                e.split_at_playhead();
            }
            if icon_button(ui, icons::TRASH, "Delete (Del) · Ripple delete (Shift+Del)", false).clicked() {
                e.delete_selection(false);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, icons::FIT, "Zoom to fit", false).clicked() {
                    let w = ui.max_rect().width();
                    e.tl_view.fit(&e.project.timeline, w);
                }
                if icon_button(ui, icons::ZOOM_IN, "Zoom in (Ctrl +)", false).clicked() {
                    e.tl_view.zoom_by(1.4);
                }
                if w > 580.0 {
                    let mut z = e.tl_view.ppf.ln();
                    ui.spacing_mut().slider_width = 90.0;
                    if ui.add(egui::Slider::new(&mut z, 0.02f32.ln()..=60f32.ln()).show_value(false)).changed() {
                        e.tl_view.ppf = z.exp();
                    }
                }
                if icon_button(ui, icons::ZOOM_OUT, "Zoom out (Ctrl −)", false).clicked() {
                    e.tl_view.zoom_by(1.0 / 1.4);
                }
                ui.separator();
                super::headers::add_track_button(e, ui, false, w < 660.0);
            });
        });
    });
}
