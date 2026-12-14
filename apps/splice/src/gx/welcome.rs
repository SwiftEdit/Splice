//! Project manager shown after the splash ("start window"), GPUI version of
//! `crate::welcome`: project cards, Settings, New Project dialog.

use super::new_project::NewProjectView;
use super::Shell;
use crate::welcome::{clone_action, Card, Welcome, WelcomeAction, SIZE};
use gpui::{canvas, div, prelude::*, px, App, Context, Entity, HitboxBehavior, MouseButton, Window};
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::widgets::{button, label, FontExt};
use splice_ui::gp::{brand, fonts, theme, vec2, window as chrome, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;

const TITLE_H: f32 = 34.0;
const CARD: (f32, f32) = (200.0, 172.0);

pub struct WelcomeView {
    welcome: Welcome,
    new_project: Entity<NewProjectView>,
    /// Settings window (edits a copy of the saved preferences).
    settings_open: bool,
    settings_page: usize,
    prefs: crate::prefs::Prefs,
    prefs_save: Option<gpui::Task<()>>,
}

pub fn open(cx: &mut App) {
    let opts = super::window_options(cx, (SIZE[0], SIZE[1]), false);
    cx.open_window(opts, |window, cx| {
        let info = crate::app::boot_info(&cx.global::<Shell>().boot);
        let new_project = cx.new(|cx| NewProjectView::new(window, cx));
        let handle = window.window_handle();
        let view = cx.new(|cx| {
            cx.observe(&new_project, |_, _, cx| cx.notify()).detach();
            let prefs = cx.global::<Shell>().settings.prefs.clone();
            WelcomeView { welcome: Welcome::new(crate::app::demo_dir(), info), new_project, settings_open: false, settings_page: 0, prefs, prefs_save: None }
        });
        cx.global_mut::<Shell>().handles.welcome = Some((handle, view.downgrade()));
        view
    })
    .detach_and_log_err(cx);
}

impl WelcomeView {
    // ---- autopilot hooks (documentation screenshots) ----

    pub fn autopilot_demo_dir(&mut self) {
        self.welcome.demo_dir = self.welcome.demo_dir.take().or_else(|| std::env::var_os("SPLICE_DEMO_MEDIA").map(std::path::PathBuf::from));
    }

    pub fn autopilot_showcase(&mut self, cx: &mut Context<Self>) {
        self.new_project.update(cx, |d, cx| d.showcase(cx));
        cx.notify();
    }

    /// Closes the New Project dialog; returns the demo media folder.
    pub fn autopilot_close_dialog(&mut self, cx: &mut Context<Self>) -> Option<std::path::PathBuf> {
        self.new_project.update(cx, |d, cx| {
            d.dialog.open = false;
            cx.notify();
        });
        self.welcome.demo_dir.clone()
    }

    fn act(&mut self, action: WelcomeAction, window: &mut Window, cx: &mut Context<Self>) {
        let opened = match action {
            WelcomeAction::New(spec) => {
                super::open_editor(cx, crate::app::project_from_spec(spec), None);
                true
            }
            WelcomeAction::Open(path) => super::open_path(cx, path),
            WelcomeAction::OpenDialog => crate::app::pick_project_file().is_some_and(|p| super::open_path(cx, p)),
            WelcomeAction::Demo(dir) => {
                super::open_editor(cx, crate::app::demo_project(), Some(dir));
                true
            }
        };
        if opened && super::editor_available() {
            window.remove_window();
        }
    }

    /// Saves changed preferences shortly after the last change.
    fn sync_prefs(&mut self, cx: &mut Context<Self>) {
        if self.prefs == cx.global::<Shell>().settings.prefs {
            return;
        }
        cx.global_mut::<Shell>().settings.prefs = self.prefs.clone();
        self.prefs_save = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
            let _ = cx.update(|cx| cx.global::<Shell>().settings.save());
        }));
    }

    fn open_new_project(&mut self, cx: &mut Context<Self>) {
        self.new_project.update(cx, |d, cx| {
            d.dialog.open = true;
            cx.notify();
        });
    }
}

impl Render for WelcomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.new_project.update(cx, |d, _| d.result.take()) {
            self.act(WelcomeAction::New(spec), window, cx);
        }
        self.sync_prefs(cx);
        let cards = self.welcome.cards(&cx.global::<Shell>().settings);
        let boot_info = self.welcome.boot_info.clone();
        let main_w = SIZE[0] - 250.0;
        let settings = self.settings_open.then(|| crate::gx::settings::show(self, cx));
        div()
            .size_full()
            .relative()
            .bg(theme::BG_DEEP)
            .font_id(&fonts::body())
            .text_color(theme::TEXT)
            // Title bar (drag), under everything else.
            .child(chrome::drag_area(div().id("drag").absolute().top_0().left_0().w_full().h(px(TITLE_H)), false))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .child(sidebar(boot_info, cx))
                    .child(self.projects(&cards, main_w, cx)),
            )
            .child(div().absolute().top_0().right_0().child(chrome::buttons(window, 32.0, false)))
            .child(self.new_project.clone())
            .children(settings)
    }
}

fn sidebar(boot_info: Vec<(String, String)>, cx: &mut Context<WelcomeView>) -> impl IntoElement {
    let settings = div()
        .id("nav-settings")
        .absolute()
        .left(px(14.0))
        .top(px(140.0))
        .w(px(250.0 - 28.0))
        .h(px(30.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(|s| s.bg(theme::alpha(theme::BG_HOVER, 0.5)))
        .flex()
        .items_center()
        .child(div().w(px(40.0)).pl(px(14.0)).flex_none().child(label(icons::SETTINGS, &fonts::regular(16.0), theme::TEXT_DIM)))
        .child(label("Settings", &fonts::regular(13.0), theme::TEXT_DIM))
        .on_click(cx.listener(|this, _, _, cx| {
            this.settings_open = true;
            cx.notify();
        }));
    let canvas = paint::paint_canvas(move |p, rect| {
        p.rect_filled(rect, 0.0, theme::BG);
        p.line_segment([rect.right_top(), rect.right_bottom()], 1.0, theme::LINE);
        let lr = Rect::from_min_size(rect.min + vec2(24.0, 28.0), Vec2::splat(44.0));
        brand::paint_logo(p, lr);
        brand::paint_wordmark(p, Pos2::new(lr.right() + 12.0, lr.center().y + 4.0), 25.0);
        let r = Rect::from_min_size(rect.min + vec2(14.0, 104.0), Vec2::new(rect.width() - 28.0, 30.0));
        p.rect_filled(r, 6.0, theme::BG_WIDGET);
        p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 2.0, theme::ACCENT);
        p.text(r.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, icons::HOME, &fonts::regular(16.0), theme::TEXT);
        p.text(r.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, "Projects", &fonts::regular(13.0), theme::TEXT);
        let mut y = rect.bottom() - 24.0 - boot_info.len() as f32 * 18.0;
        p.text(Pos2::new(rect.left() + 24.0, y - 14.0), Align2::LEFT_CENTER, "SYSTEM", &fonts::semibold(10.0), theme::TEXT_FAINT);
        for (k, v) in &boot_info {
            let kr = p.text(Pos2::new(rect.left() + 24.0, y + 6.0), Align2::LEFT_CENTER, k.clone(), &fonts::regular(11.0), theme::TEXT_DIM);
            let room = rect.right() - 20.0 - kr.right() - 12.0;
            p.text_fit(Pos2::new(rect.right() - 20.0, y + 6.0), Align2::RIGHT_CENTER, v, &fonts::regular(11.0), theme::TEXT_FAINT, room);
            y += 18.0;
        }
    })
    .size_full();
    div().relative().w(px(250.0)).h_full().flex_none().child(canvas).child(settings)
}

impl WelcomeView {
    fn projects(&self, cards: &[Card], width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let inner_w = width - 72.0;
        let cols = ((inner_w + 16.0) / (CARD.0 + 16.0)).floor().max(1.0) as usize;
        let new_btn = button("new", format!("{}  New Project", icons::PLUS))
            .bg(theme::ACCENT)
            .text_color(gpui::black())
            .font_id(&fonts::semibold(12.5))
            .on_click(cx.listener(|this, _, _, cx| this.open_new_project(cx)));
        let open_btn = button("open", format!("{}  Open…", icons::FOLDER_OPEN))
            .on_click(cx.listener(|this, _, window, cx| this.act(WelcomeAction::OpenDialog, window, cx)));
        let mut grid = div().flex().flex_wrap().gap(px(16.0)).w(px(cols as f32 * (CARD.0 + 16.0)));
        grid = grid.child(new_card().on_click(cx.listener(|this, _, _, cx| this.open_new_project(cx))));
        for (i, c) in cards.iter().enumerate() {
            let action = clone_action(&c.action);
            grid = grid.child(project_card(i, c.name.clone(), c.sub.clone()).on_click(cx.listener(move |this, _, window, cx| this.act(clone_action(&action), window, cx))));
        }
        div()
            .w(px(width))
            .h_full()
            .flex_none()
            .pt(px(TITLE_H + 8.0))
            .px(px(36.0))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(label("Projects", &fonts::semibold(24.0), theme::TEXT))
                    .child(div().flex_1())
                    .child(div().flex().gap(px(6.0)).child(open_btn).child(new_btn)),
            )
            .child(label("Click a project to open it.", &fonts::body(), theme::TEXT_DIM))
            .child(div().h(px(13.0)))
            .child(grid)
    }

}

fn new_card() -> gpui::Stateful<gpui::Div> {
    div().id("new-card").w(px(CARD.0)).h(px(CARD.1)).child(
        canvas(
            |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
            |b, hitbox, window, cx| {
                let hover = hitbox.is_hovered(window);
                let rect = paint::rect(b);
                let mut p = Painter::new(window, cx);
                let c = if hover { theme::ACCENT } else { theme::LINE_SOFT };
                p.rect(rect, 8.0, if hover { theme::BG_HEADER } else { theme::BG }, 1.0, c);
                p.text(rect.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, icons::PLUS, &fonts::regular(30.0), c);
                p.text(rect.center() + vec2(0.0, 24.0), Align2::CENTER_CENTER, "New Project", &fonts::semibold(13.0), theme::TEXT);
            },
        )
        .size_full(),
    )
}

fn project_card(seed: usize, name: String, sub: String) -> gpui::Stateful<gpui::Div> {
    div().id(("card", seed)).w(px(CARD.0)).h(px(CARD.1)).on_mouse_down(MouseButton::Left, |_, _, _| {}).child(
        canvas(
            |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
            move |b, hitbox, window, cx| {
                let hover = hitbox.is_hovered(window);
                let rect = paint::rect(b);
                let mut p = Painter::new(window, cx);
                p.rect_filled(rect, 8.0, if hover { theme::BG_HEADER } else { theme::BG });
                let thumb = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::new(CARD.0 - 16.0, 112.0));
                let palette = [theme::CLIP_VIDEO, theme::ACCENT_HOT, theme::CLIP_AUDIO, theme::CLIP_SURROUND, theme::ACCENT];
                p.rect_filled(thumb, 5.0, theme::BG_DEEP);
                for row in 0..4 {
                    let mut x = thumb.left() + 8.0 + ((seed * 13 + row * 29) % 30) as f32;
                    let y = thumb.top() + 14.0 + row as f32 * 22.0;
                    for k in 0..4 {
                        let w = 24.0 + ((seed * 31 + row * 17 + k * 23) % 50) as f32;
                        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 14.0)).intersect(thumb.shrink(4.0));
                        p.rect_filled(r, 2.0, theme::alpha(palette[(seed + row + k) % palette.len()], 0.75));
                        x += w + 3.0;
                    }
                }
                if hover {
                    p.rect_stroke(rect, 8.0, 1.0, theme::ACCENT);
                }
                p.text(Pos2::new(rect.left() + 12.0, thumb.bottom() + 18.0), Align2::LEFT_CENTER, name, &fonts::semibold(13.0), theme::TEXT);
                p.text(Pos2::new(rect.left() + 12.0, thumb.bottom() + 38.0), Align2::LEFT_CENTER, sub, &fonts::regular(11.0), theme::TEXT_DIM);
            },
        )
        .size_full(),
    )
}

impl crate::gx::settings::SettingsHost for WelcomeView {
    fn prefs(&self) -> &crate::prefs::Prefs {
        &self.prefs
    }
    fn prefs_mut(&mut self) -> &mut crate::prefs::Prefs {
        &mut self.prefs
    }
    fn settings_page(&mut self) -> &mut usize {
        &mut self.settings_page
    }
    fn close_settings(&mut self) {
        self.settings_open = false;
    }
    fn engine(&self) -> Option<&splice_engine::Engine> {
        None
    }
}
