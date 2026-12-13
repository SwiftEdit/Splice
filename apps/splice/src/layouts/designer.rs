//! "Speaker Layout" dialog: click speakers on/off (ear level, height, subs),
//! start from a preset, name it and save it as your own preset.

use super::{map, store};
use egui::{Color32, RichText, Vec2};
use splice_core::{ChannelLayout, TrackId, PRESETS};
use splice_ui::{fonts, icons, theme};

/// What the designed layout is applied to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Track(TrackId),
    NewTrack,
    Master,
    Export,
}

#[derive(Default)]
pub struct LayoutDesigner {
    pub open: Option<Target>,
    pub layout: Option<ChannelLayout>,
    name: String,
    /// Layout applied with "Apply" in frontends that cannot return it from
    /// [`Self::show`] (GPUI: set by the dialog, taken by `gx::designer::take_result`).
    pub result: Option<(Target, ChannelLayout)>,
    /// Frontend-owned dialog state (GPUI keeps its text field and pending
    /// clicks here); `None` while closed or in egui.
    pub frontend: Option<Box<dyn std::any::Any>>,
}

impl LayoutDesigner {
    pub fn open(&mut self, target: Target, start: ChannelLayout) {
        self.open = Some(target);
        self.layout = Some(start);
        self.name = store::display_name(start);
    }

    /// Name typed for the layout (saved with "Save as Preset").
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    /// Switches one speaker on or off (never the last one) and renames the layout.
    pub fn toggle(&mut self, s: splice_core::Speaker) {
        let next = self.layout.unwrap_or(ChannelLayout::Stereo).toggled(s);
        if !next.is_empty() {
            self.layout = Some(next);
            self.name = store::display_name(next);
        }
    }

    /// Starts from a preset or a saved layout.
    pub fn pick(&mut self, layout: ChannelLayout, name: &str) {
        self.layout = Some(layout);
        self.name = name.to_string();
    }

    /// Shows the dialog; returns the target and layout when "Apply" is pressed.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<(Target, ChannelLayout)> {
        let target = self.open?;
        let mut layout = self.layout.unwrap_or(ChannelLayout::Stereo);
        let mut result = None;
        let mut close = false;
        let frame = egui::Frame::new().fill(theme::BG_PANEL).corner_radius(10).inner_margin(18).stroke((1.0, theme::LINE));
        let modal = egui::Modal::new(egui::Id::unique("layout-designer")).frame(frame).show(ctx, |ui| {
            ui.set_width(900.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}  Speaker Layout", icons::SPEAKERPHONE)).font(fonts::semibold(17.0)).color(theme::TEXT));
                ui.label(RichText::new("Click speakers to add or remove them: ear level, height (top) and subwoofers.").color(theme::TEXT_FAINT));
            });
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                self.preset_list(ui, &mut layout);
                ui.add_space(8.0);
                if let Some(s) = map::interactive(ui, Vec2::new(420.0, 420.0), layout) {
                    let next = layout.toggled(s);
                    if !next.is_empty() {
                        layout = next;
                        self.name = store::display_name(layout);
                    }
                }
                ui.add_space(8.0);
                egui::ScrollArea::vertical().id_salt("channels").max_height(420.0).show(ui, |ui| ui.vertical(|ui| channel_list(ui, layout)));
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Name").color(theme::TEXT_DIM));
                ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(220.0));
                let custom = layout.preset_name().is_none();
                if ui.add_enabled(custom && !self.name.trim().is_empty(), egui::Button::new(format!("{}  Save as Preset", icons::SAVE))).clicked() {
                    store::save_user(self.name.trim(), layout);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let apply = egui::Button::new(RichText::new(format!("{}  Apply", icons::CHECK)).color(Color32::BLACK).font(fonts::semibold(13.0)))
                        .fill(theme::ACCENT)
                        .min_size(Vec2::new(110.0, 30.0));
                    if ui.add(apply).clicked() {
                        result = Some((target, layout));
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        });
        self.layout = Some(layout);
        if close || modal.should_close() {
            self.open = None;
        }
        result
    }

    fn preset_list(&mut self, ui: &mut egui::Ui, layout: &mut ChannelLayout) {
        egui::Frame::new().fill(theme::BG_DEEP).corner_radius(8).inner_margin(8).show(ui, |ui| {
            ui.set_width(190.0);
            ui.set_height(404.0);
            egui::ScrollArea::vertical().max_height(404.0).show(ui, |ui| ui.vertical(|ui| {
                ui.set_width(190.0);
                let own = store::user_layouts();
                ui.label(RichText::new("MY LAYOUTS").small().color(theme::TEXT_FAINT));
                if own.is_empty() {
                    ui.label(RichText::new("None yet. Design one and save it.").small().color(theme::TEXT_FAINT));
                }
                for u in own {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(*layout == u.layout, &u.name).clicked() {
                            *layout = u.layout;
                            self.name = u.name.clone();
                        }
                        if ui.small_button(icons::TRASH).on_hover_text("Delete preset").clicked() {
                            store::remove_user(&u.name);
                        }
                    });
                }
                ui.add_space(8.0);
                ui.label(RichText::new("PRESETS").small().color(theme::TEXT_FAINT));
                for (name, l) in PRESETS {
                    if ui.selectable_label(*layout == l, format!("{name}")).clicked() {
                        *layout = l;
                        self.name = name.to_string();
                    }
                }
            }));
        });
    }
}

/// Channel order (as rendered / exported) with speaker names.
fn channel_list(ui: &mut egui::Ui, layout: ChannelLayout) {
    ui.set_width(230.0);
    ui.label(RichText::new(layout.badge()).font(fonts::semibold(28.0)).color(theme::ACCENT));
    ui.label(RichText::new(format!("{} channels", layout.channels())).color(theme::TEXT_DIM));
    ui.add_space(8.0);
    for (i, s) in layout.speakers().iter().enumerate() {
        let color = if s.top { theme::ACCENT_HOT } else if s.is_lfe() { theme::SOLO } else { theme::TEXT };
        ui.label(RichText::new(format!("{:>2}  {:<4} {}", i + 1, s.label, s.name)).font(fonts::mono(10.0)).color(color));
    }
}
