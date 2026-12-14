//! Top bar = window title bar: logo, File / Edit menus, panel toggles,
//! project name, window buttons. The empty space moves the window.

use super::{Editor, Page};
use egui::{Align, Align2, Button, Layout, Rect, RichText, Ui};
use splice_ui::widgets::tab_toggle;
use splice_ui::{fonts, icons, theme, window};

pub const HEIGHT: f32 = 38.0;

pub fn show(e: &mut Editor, ui: &mut Ui) {
    let rect = ui.max_rect();
    window::drag_area(ui, rect, true);
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], egui::Stroke::new(1.0, theme::LINE));
    let title = e.project.name.clone();
    let state = if e.dirty { "Edited" } else { "Saved" };
    use crate::editor::rename::Rename;
    let p = ui.painter();
    let galley = p.layout_no_wrap(title.clone(), fonts::semibold(13.0), theme::TEXT);
    let r = Align2::CENTER_CENTER.anchor_size(rect.center(), galley.size());
    if e.is_renaming(Rename::Project) {
        e.rename_field(ui, Rename::Project, Rect::from_center_size(rect.center(), egui::vec2(240.0, 22.0)));
    } else {
        ui.painter().galley(r.min, galley, theme::TEXT);
        // Double-click the project name to rename the project.
        let resp = ui.interact(r, ui.scope_id().with("project-title"), egui::Sense::click());
        e.rename_on_double_click(&resp, Rename::Project);
    }
    let r = if e.is_renaming(Rename::Project) { Rect::from_center_size(rect.center(), egui::vec2(240.0, 22.0)) } else { r };
    ui.painter().text(r.right_center() + egui::vec2(10.0, 0.0), Align2::LEFT_CENTER, state, fonts::regular(11.0), theme::TEXT_FAINT);
    let controls = rect.with_max_x(rect.right() - window::buttons_width(true));
    ui.scope_builder(egui::UiBuilder::new().max_rect(controls), |ui| {
        ui.horizontal_centered(|ui| {
            ui.add_space(10.0);
            let logo = splice_ui::brand::logo_texture(ui.ctx());
            ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(18.0, 18.0)));
            ui.add_space(4.0);
            ui.menu_button(menu_label("File"), |ui| file_menu(e, ui));
            ui.menu_button(menu_label("Edit"), |ui| edit_menu(e, ui));
            ui.add_space(10.0);
            if tab_toggle(ui, icons::PHOTO_VIDEO, "Media Pool", e.show.pool).clicked() {
                e.show.pool = !e.show.pool;
            }
            if tab_toggle(ui, icons::WAND, "Effects", e.show.effects).clicked() {
                e.show.effects = !e.show.effects;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                if tab_toggle(ui, icons::ADJUST, "Inspector", e.show.inspector).clicked() {
                    e.show.inspector = !e.show.inspector;
                }
                if tab_toggle(ui, icons::ADJUSTMENTS, "Mixer", e.show.mixer).clicked() {
                    e.show.mixer = !e.show.mixer;
                }
            });
        });
    });
    window::buttons(ui, rect, true);
}

fn menu_label(s: &str) -> RichText {
    RichText::new(s).font(fonts::regular(12.5)).color(theme::TEXT_DIM)
}

fn item(ui: &mut Ui, icon: &str, label: &str, shortcut: &str) -> bool {
    ui.add(Button::new(format!("{icon}  {label}")).shortcut_text(shortcut)).clicked()
}

fn file_menu(e: &mut Editor, ui: &mut Ui) {
    ui.set_min_width(260.0);
    if item(ui, icons::SAVE, "Save Project", "Ctrl+S") {
        e.save(false);
    }
    if item(ui, icons::COPY, "Save Project As…", "Ctrl+Shift+S") {
        e.save(true);
    }
    if item(ui, icons::PACKAGE, "Save Project with Media…", "") {
        e.save_with_media();
    }
    ui.label(RichText::new("Copies all video and audio files into the\nproject folder, to open it on another computer.").font(fonts::regular(10.5)).color(theme::TEXT_FAINT));
    if item(ui, icons::DOWNLOAD, "Export Project…", "") {
        e.export_project_dialog();
    }
    ui.separator();
    if item(ui, icons::IMPORT, "Import Media…", "Ctrl+I") {
        e.import_dialog();
    }
    if item(ui, icons::EXPORT, "Export…", "") {
        e.page = Page::Deliver;
    }
    ui.separator();
    if item(ui, icons::SETTINGS, "Settings…", "") {
        e.settings_open = true;
    }
    ui.separator();
    if item(ui, icons::HOME, "Close Project", "") {
        e.close_project();
    }
}

fn edit_menu(e: &mut Editor, ui: &mut Ui) {
    ui.set_min_width(240.0);
    if item(ui, icons::UNDO, "Undo", "Ctrl+Z") {
        e.undo();
    }
    if item(ui, icons::REDO, "Redo", "Ctrl+Shift+Z") {
        e.redo();
    }
    ui.separator();
    if item(ui, icons::BLADE, "Split at Playhead", "Ctrl+B") {
        e.split_at_playhead();
    }
    if item(ui, icons::TRASH, "Delete", "Del") {
        e.delete_selection(false);
    }
    if item(ui, icons::TRASH, "Ripple Delete", "Shift+Del") {
        e.delete_selection(true);
    }
    ui.separator();
    if item(ui, icons::POINTER, "Select All", "Ctrl+A") {
        e.selection = e.project.timeline.clips.iter().map(|c| c.id).collect();
    }
}
