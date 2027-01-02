//! The window with everything the user can change.
//!
//! The window draws the navigation, the title and the scroll area. A page is a view of its
//! own below that: it implements [`Content`] and has one line in [`PAGES`].

mod about;
mod appearance;
mod arrival;
mod assistants;
#[cfg(feature = "snapshots")]
mod demo;
mod devices;
mod drawings;
mod exchange;
mod folders;
mod general;
pub mod guide;
mod page;
mod panel;
mod recorder;
mod recording;
mod screenshots;
mod shortcuts;
mod speed;
mod titlebar;
mod updates;
mod words;

use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

use copyard_core::{lang::text, mark, t};
use copyard_platform::foreground;
use gpui::{
    Animation, AnimationExt, AnyView, App, AppContext, AsyncApp, Bounds, Context, Entity, FocusHandle,
    FontWeight, Global, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels, Render, RenderImage,
    Role, ScrollHandle, SharedString, SpringAnimation, StatefulInteractiveElement, Styled, Subscription,
    Task, TitlebarOptions, WeakEntity, Window, WindowBounds, WindowDecorations, WindowHandle, WindowOptions,
    actions, div, ease_out_quint, img, point, prelude::FluentBuilder, px, size, transparent_black,
};
use gpui_base::Scrollbar;

#[cfg(feature = "snapshots")]
pub use exchange::ExchangePage;
#[cfg(feature = "snapshots")]
pub use shortcuts::Global as GlobalShortcut;

use crate::{
    model::{Change, Model, pictures},
    request::{Purpose, SettingsPage},
    theme::ActiveTheme,
    ui::{FONT, Icon, IconButton, LOGO, SLIDE, column, focus_ring, forget_pointer, key, news_dot, row},
};
use guide::Guide;

actions!(settings, [Close, NextPage, PreviousPage, Back, Play, FocusNext, FocusPrevious]);

/// From the guide to the settings.
const BACK: &str = if cfg!(target_os = "macos") { "cmd-[" } else { "alt-left" };

pub fn bind_keys(cx: &mut App) {
    const WINDOW: &str = "Settings";
    const NAVIGATION: &str = "Settings > Navigation";
    cx.bind_keys([
        key("escape", Close, WINDOW, cx),
        key("secondary-w", Close, WINDOW, cx),
        key("tab", FocusNext, WINDOW, cx),
        key("shift-tab", FocusPrevious, WINDOW, cx),
        key("ctrl-tab", NextPage, WINDOW, cx),
        key("ctrl-shift-tab", PreviousPage, WINDOW, cx),
        key("ctrl-pagedown", NextPage, WINDOW, cx),
        key("ctrl-pageup", PreviousPage, WINDOW, cx),
        key("down", NextPage, NAVIGATION, cx),
        key("up", PreviousPage, NAVIGATION, cx),
        key("space", Play, NAVIGATION, cx),
        key(BACK, Back, WINDOW, cx),
    ]);
}

/// What a page shows below its title.
trait Content: Render + Sized {
    fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Self;
}

struct Page {
    page: SettingsPage,
    title: &'static str,
    icon: Icon,
    build: fn(&Entity<Model>, &mut Window, &mut App) -> AnyView,
}

/// The pages in the order of the navigation. A page that is not here cannot be opened.
const PAGES: &[Page] = &[
    page::<general::General>(SettingsPage::General, mark!("General"), Icon::Settings),
    page::<shortcuts::Shortcuts>(SettingsPage::Shortcuts, mark!("Shortcuts"), Icon::Keyboard),
    page::<panel::PanelPage>(SettingsPage::Panel, mark!("Panel"), Icon::Sidebar),
    page::<appearance::AppearancePage>(SettingsPage::Appearance, mark!("Appearance"), Icon::Palette),
    page::<recording::Recording>(SettingsPage::Recording, mark!("Recording"), Icon::Clipboard),
    page::<folders::Folders>(SettingsPage::Folders, mark!("Folders"), Icon::Folder),
    page::<screenshots::Screenshots>(SettingsPage::Screenshots, mark!("Screenshots"), Icon::Screenshot),
    page::<exchange::ExchangePage>(SettingsPage::Import, mark!("Import and export"), Icon::ArrowSwap),
    page::<devices::DevicesPage>(SettingsPage::Devices, mark!("Devices"), Icon::Devices),
    page::<assistants::Assistants>(SettingsPage::Assistants, mark!("Assistants"), Icon::Bot),
    page::<about::About>(SettingsPage::About, mark!("About"), Icon::Info),
];

const fn page<C: Content>(page: SettingsPage, title: &'static str, icon: Icon) -> Page {
    fn build<C: Content>(model: &Entity<Model>, window: &mut Window, cx: &mut App) -> AnyView {
        let model = model.clone();
        cx.new(|cx| C::new(model, window, cx)).into()
    }
    Page { page, title, icon, build: build::<C> }
}

/// The pages about something that exists here.
fn pages() -> Vec<&'static Page> {
    let is_empty = |page| page == SettingsPage::Screenshots && !Purpose::Picture.is_available();
    PAGES.iter().filter(|entry| !is_empty(entry.page)).collect()
}

fn entry(page: SettingsPage) -> &'static Page {
    pages().into_iter().find(|entry| entry.page == page).unwrap_or(&PAGES[0])
}

/// The settings window, from the moment it is asked for.
enum Opened {
    /// It is on its way, and shows this page when it is there.
    Soon(SettingsPage),
    Yes(WindowHandle<SettingsWindow>),
}

impl Global for Opened {}

/// Opens the settings, or brings them to the front when they are open.
pub fn open(model: &Entity<Model>, page: SettingsPage, cx: &mut App) {
    let model = model.clone();
    // Not from inside an update of the window itself.
    cx.defer(move |cx| {
        if !bring_to_front(page, cx) {
            open_window(model, page, cx);
        }
    });
}

/// Returns `false` when there is no window yet.
fn bring_to_front(page: SettingsPage, cx: &mut App) -> bool {
    if !cx.has_global::<Opened>() {
        return false;
    }
    match cx.global_mut::<Opened>() {
        Opened::Soon(wanted) => {
            *wanted = page;
            true
        }
        Opened::Yes(window) => {
            let window = *window;
            let shown = window.update(cx, |settings, window, cx| {
                settings.show(page, window, cx);
                // macOS keeps the windows of an app behind the active one until it is active itself.
                cx.activate(true);
                window.activate_window();
            });
            shown.is_ok()
        }
    }
}

fn open_window(model: Entity<Model>, page: SettingsPage, cx: &mut App) {
    cx.set_global(Opened::Soon(page));
    let options = window_options(cx);
    let opened = cx.open_window(options, move |window, cx| {
        window.set_window_title(t!("Copyard settings"));
        cx.new(|cx| {
            let mut settings = SettingsWindow::new(model, window, cx);
            settings.show(page, window, cx);
            settings
        })
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let opened = opened.await;
        cx.update(|cx| match opened {
            Ok(window) => {
                let page = match cx.global::<Opened>() {
                    Opened::Soon(page) => *page,
                    Opened::Yes(_) => page,
                };
                cx.set_global(Opened::Yes(window));
                bring_to_front(page, cx);
            }
            Err(error) => {
                log::error!("the settings could not be opened: {error}");
                cx.remove_global::<Opened>();
            }
        });
    })
    .detach();
}

fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(880.), px(640.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(720.), px(480.))),
        titlebar: Some(TitlebarOptions {
            title: Some(t!("Copyard settings").into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.), px(16.))),
        }),
        window_decorations: Some(WindowDecorations::Client),
        // macOS would move the window by a strip of its own height, which is lower than ours.
        app_owns_titlebar_drag: true,
        app_id: Some("copyard".to_owned()),
        ..Default::default()
    }
}

pub struct SettingsWindow {
    model: Entity<Model>,
    page: SettingsPage,
    content: AnyView,
    /// It is in front of the page while it is open.
    guide: Option<Entity<Guide>>,
    /// The chapter of the guide that was open last.
    chapter: usize,
    scroll: ScrollHandle,
    /// Tab was pressed, and the control it reached may be out of sight.
    reveal: Rc<Cell<bool>>,
    focus: FocusHandle,
    navigation: FocusHandle,
    logo: Option<Arc<RenderImage>>,
    /// The color of the line around the window, as the system knows it.
    edge: Option<Hsla>,
    /// What went wrong a moment ago.
    problem: Option<(SharedString, Task<()>)>,
    #[cfg(feature = "snapshots")]
    demo: demo::Demo,
    _subscriptions: [Subscription; 3],
}

/// Height of the strip at the top that moves the window.
const STRIP: f32 = 44.;
const SIDEBAR: f32 = 204.;
/// Height of a page in the navigation, the space between two, and the space beside them.
const TAB: f32 = 32.;
const TAB_GAP: f32 = 2.;
const TABS_EDGE: f32 = 10.;
const SMALL_LOGO: f32 = 20.;
/// Space at both sides of a page, and the width it does not grow beyond.
const MARGIN: f32 = 36.;
const WIDEST: f32 = 680.;

impl SettingsWindow {
    pub fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> SettingsWindow {
        let problems = cx.subscribe(&model, |settings, model, change: &Change, cx| {
            // This one stays in sight for as long as it lasts.
            let trouble = model.read(cx).settings_trouble();
            if let Change::Problem(problem) = change
                && trouble != Some(problem)
            {
                settings.report(problem.to_string().into(), cx);
            }
        });
        // A button can go away while it has the keyboard, like the one that removes an app.
        let focus = cx.on_focus_lost(window, |settings, window, cx| window.focus(&settings.navigation, cx));
        // The window is closed a moment later, and then Copyard has nothing to do in front.
        let closed =
            cx.on_release(|_, cx| cx.spawn(async |_: &mut AsyncApp| foreground::step_back()).detach());
        let first = entry(SettingsPage::default());
        let navigation = cx.focus_handle().tab_index(0).tab_stop(true);
        window.focus(&navigation, cx);
        let logo = pictures::decode(LOGO, Some((SMALL_LOGO * window.scale_factor()).round() as u32));
        SettingsWindow {
            page: first.page,
            content: (first.build)(&model, window, cx),
            guide: None,
            chapter: 0,
            model,
            scroll: ScrollHandle::new(),
            reveal: Rc::default(),
            focus: cx.focus_handle(),
            navigation,
            logo: logo.ready(),
            edge: None,
            problem: None,
            #[cfg(feature = "snapshots")]
            demo: demo::Demo::default(),
            _subscriptions: [problems, focus, closed],
        }
    }

    fn show(&mut self, page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) {
        if page == SettingsPage::Guide {
            return self.show_guide(window, cx);
        }
        let was_covered = self.leave_guide(cx);
        let entry = entry(page);
        if entry.page == self.page && !was_covered {
            return;
        }
        self.page = entry.page;
        self.content = (entry.build)(&self.model, window, cx);
        self.scroll = ScrollHandle::new();
        // The control that had the focus may be gone with its page.
        window.focus(&self.navigation, cx);
        cx.notify();
    }

    fn show_guide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.guide.is_none() {
            let (model, chapter) = (self.model.clone(), self.chapter);
            self.guide = Some(cx.new(|cx| Guide::new(model, chapter, window, cx)));
            window.focus(&self.navigation, cx);
            cx.notify();
        }
    }

    /// Returns `false` when the guide was not open.
    fn leave_guide(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(guide) = self.guide.take() else { return false };
        self.chapter = guide.read(cx).chosen();
        true
    }

    /// From the guide to the page that was open before.
    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.guide.is_some() {
            self.show(self.page, window, cx);
        }
    }

    /// Shows the page before or after the current one, going around at the ends. In the guide it is
    /// the chapter.
    fn step(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(guide) = &self.guide {
            return guide.update(cx, |guide, cx| guide.step(step, cx));
        }
        let pages = pages();
        let position = pages.iter().position(|entry| entry.page == self.page).unwrap_or_default();
        let next = (position as isize + step).rem_euclid(pages.len() as isize);
        self.show(pages[next as usize].page, window, cx);
    }

    fn move_focus(&mut self, step: fn(&mut Window, &mut App), window: &mut Window, cx: &mut Context<Self>) {
        self.reveal.set(true);
        step(window, cx);
    }

    /// Scrolls to the control that Tab has reached, once it is known where that is.
    fn follow_focus(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
        let (scroll, reveal, view) = (self.scroll.clone(), self.reveal.clone(), cx.weak_entity());
        move |_, window, cx| {
            let focused = window.take_autoscroll().filter(|_| reveal.replace(false));
            let way = focused.map_or(px(0.), |focused| way_into_view(focused, scroll.bounds()));
            if way == px(0.) {
                return;
            }
            let offset = scroll.offset();
            scroll.set_offset(point(offset.x, offset.y + way));
            let view = view.clone();
            window.defer(cx, move |_, cx| {
                let _ = view.update(cx, |_, cx| cx.notify());
            });
        }
    }

    /// Tells the system which color the line around the window has. It draws that line itself.
    fn color_edge(&mut self, window: &Window, cx: &mut Context<Self>) {
        let edge = cx.theme().edge();
        if self.edge.replace(edge) != Some(edge) {
            let color = edge.to_rgb();
            let part = |part: f32| (part * 255.).round() as u8;
            copyard_platform::window::set_edge(window, [color.r, color.g, color.b].map(part));
        }
    }

    fn report(&mut self, problem: SharedString, cx: &mut Context<Self>) {
        let hide = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(Duration::from_secs(12)).await;
            let _ = this.update(cx, |this, cx| {
                this.problem = None;
                cx.notify();
            });
        });
        self.problem = Some((problem, hide));
        cx.notify();
    }

    fn render_navigation(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let ringed = self.navigation.is_focused(window) && window.last_input_was_keyboard();
        let pages = pages();
        let position = pages.iter().position(|entry| entry.page == self.page).unwrap_or_default();
        let place = px(position as f32 * (TAB + TAB_GAP));
        // One background for all pages, which slides to the chosen one.
        let chosen = div()
            .absolute()
            .left(px(TABS_EDGE))
            .right(px(TABS_EDGE))
            .h(px(TAB))
            .rounded(px(9.))
            .map(|chosen| match theme.dark {
                true => chosen.bg(theme.field),
                false => chosen.bg(theme.sheet).shadow_sm(),
            })
            .border_2()
            .border_color(if ringed { theme.accent_ink } else { transparent_black() })
            .with_spring("chosen", SpringAnimation::new(SLIDE).to(place), |chosen, top| chosen.top(top));
        let has_news = self.model.read(cx).updates().newer.is_some();
        let pages = pages.into_iter().map(|entry| {
            let page = entry.page;
            let active = page == self.page;
            row()
                .id(entry.title)
                .role(Role::Tab)
                .aria_label(text(entry.title))
                .aria_selected(active)
                .relative()
                .flex_none()
                .gap(px(10.))
                .h(px(TAB))
                .px(px(10.))
                .rounded(px(9.))
                .cursor_pointer()
                .text_color(if active { theme.ink } else { theme.ink2 })
                .map(|line| match active {
                    true => line.font_weight(FontWeight::MEDIUM),
                    false => line.hover(|style| style.bg(theme.field).text_color(theme.ink)),
                })
                .on_click(cx.listener(move |settings, _, window, cx| settings.show(page, window, cx)))
                .child(entry.icon.size(px(18.)))
                .child(div().flex_1().child(text(entry.title)))
                .when(has_news && page == SettingsPage::About, |line| line.child(news_dot(&theme)))
        });
        column()
            .id("pages")
            .key_context("Navigation")
            .track_focus(&self.navigation)
            .role(Role::TabList)
            .aria_label(t!("Pages"))
            .relative()
            .px(px(TABS_EDGE))
            .gap(px(TAB_GAP))
            .child(chosen)
            .children(pages)
    }

    /// The way into the guide, apart from the pages, because it changes nothing.
    fn render_way_to_guide(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let line = row().id("guide").role(Role::Button).aria_label(t!("Guide"));
        focus_ring(line, &"guide".into(), window, cx)
            .flex_none()
            .mx(px(TABS_EDGE))
            .mb(px(12.))
            .gap(px(10.))
            .h(px(TAB))
            .px(px(8.))
            .rounded(px(9.))
            .cursor_pointer()
            .text_color(theme.ink2)
            .hover(|style| style.bg(theme.field).text_color(theme.ink))
            .on_click(cx.listener(|settings, _, window, cx| settings.show_guide(window, cx)))
            .child(Icon::Lightbulb.size(px(18.)).text_color(theme.pin))
            .child(div().flex_1().child(t!("Guide")))
            .child(Icon::ChevronRight.size(px(14.)).text_color(theme.ink3))
    }

    /// What is at the top of the sidebar while the guide is open.
    fn render_way_back(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // macOS has its own buttons in this corner. They end at 76, and their middle is at 23.
        let (left, bottom) = if cfg!(target_os = "macos") { (86., 6.) } else { (12., 0.) };
        row()
            .flex_none()
            .h(px(STRIP + 8.))
            .pl(px(left))
            .pb(px(bottom))
            .gap(px(6.))
            .child(
                IconButton::new("back", Icon::ArrowLeft, t!("Back to the settings"))
                    .tab()
                    .on_click(cx.listener(|settings, _, window, cx| settings.go_back(window, cx))),
            )
            .child(
                titlebar::move_area("guide-strip")
                    .flex_1()
                    .h_full()
                    .child(row().size_full().font_weight(FontWeight::SEMIBOLD).child(t!("Guide"))),
            )
    }

    fn render_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let title = entry(self.page).title;
        let inner = column()
            .flex_none()
            .w_full()
            .max_w(px(WIDEST + 2. * MARGIN))
            .mx_auto()
            .px(px(MARGIN))
            .pb(px(36.))
            .child(
                div()
                    .id("title")
                    .role(Role::Heading)
                    .pb(px(18.))
                    .text_size(px(22.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(title)),
            )
            .child(self.content.clone())
            .with_animation(
                title,
                Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                |page, shown| page.opacity(shown).top(px(8. * (1. - shown))),
            );
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                column()
                    .on_children_prepainted(self.follow_focus(cx))
                    .id("page")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .text_color(theme.ink)
                    .child(inner),
            )
            .child(Scrollbar::vertical(&self.scroll))
    }

    fn render_problem(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let theme = *cx.theme();
        let passing = self.problem.as_ref().map(|(problem, _)| problem.clone());
        let can_close = passing.is_some();
        let problem = passing.or_else(|| self.model.read(cx).settings_trouble().map(Into::into))?;
        Some(
            row()
                .flex_none()
                .mx(px(MARGIN))
                .mb(px(14.))
                .gap(px(9.))
                .pl(px(12.))
                .pr(px(if can_close { 6. } else { 12. }))
                .py(px(6.))
                .rounded(px(10.))
                .bg(theme.popover)
                .border_1()
                .border_color(theme.line)
                .shadow_md()
                .child(Icon::Warning.size(px(17.)).text_color(theme.warning))
                .child(div().flex_1().min_w_0().line_height(px(18.)).child(problem))
                .when(can_close, |line| {
                    line.child(
                        IconButton::new("dismiss", Icon::DismissSmall, t!("Close")).size(26.).tab().on_click(
                            cx.listener(|settings, _, _, cx| {
                                settings.problem = None;
                                cx.notify();
                            }),
                        ),
                    )
                }),
        )
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "snapshots")]
        self.demo_before_drawing();
        self.color_edge(window, cx);
        let theme = *cx.theme();
        let scrolled = -f32::from(self.scroll.offset().y);
        // The title takes its place in the strip once it is out of sight above.
        let small_title = ((scrolled - 14.) / 14.).clamp(0., 1.);
        let guide = self.guide.clone();
        let pages = guide.is_none().then(|| {
            column()
                .size_full()
                .child(titlebar::move_area("sidebar-strip").h(px(STRIP + 8.)).flex_none().when(
                    !cfg!(target_os = "macos"),
                    |strip| {
                        strip.child(
                            row()
                                .size_full()
                                .px(px(19.))
                                .gap(px(9.))
                                .children(self.logo.clone().map(|logo| img(logo).size(px(SMALL_LOGO))))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child("Copyard")),
                        )
                    },
                ))
                .child(self.render_navigation(window, cx))
                .child(div().flex_1())
                .child(self.render_way_to_guide(window, cx))
        });
        let chapters = guide.as_ref().map(|guide| {
            column().size_full().child(self.render_way_back(cx)).child(guide::list(
                guide,
                &self.navigation,
                window,
                cx,
            ))
        });
        let sidebar = div().flex_none().w(px(SIDEBAR)).h_full().children(pages).children(chapters);
        let small_title = if guide.is_some() { 0. } else { small_title };
        let strip = row()
            .flex_none()
            .items_start()
            .h(px(STRIP))
            .border_b_1()
            .border_color(theme.line.opacity(small_title))
            .child(
                titlebar::move_area("strip").flex_1().h_full().child(
                    row()
                        .size_full()
                        .px(px(MARGIN))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .opacity(small_title)
                        .child(text(entry(self.page).title)),
                ),
            )
            .child(titlebar::caption_buttons(window, cx));
        let content = column()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(strip)
            .map(|content| match guide {
                Some(guide) => content.child(div().flex_1().min_h_0().child(guide)),
                None => content.child(self.render_page(cx)),
            })
            .children(self.render_problem(cx));
        let window_content = row()
            .size_full()
            .items_start()
            .bg(theme.window)
            .font_family(FONT)
            .text_size(px(13.))
            .text_color(theme.ink)
            .child(sidebar)
            .child(content);
        div()
            .key_context("Settings")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|_, _: &Close, window, _| window.remove_window()))
            .on_action(cx.listener(|settings, _: &NextPage, window, cx| settings.step(1, window, cx)))
            .on_action(cx.listener(|settings, _: &PreviousPage, window, cx| settings.step(-1, window, cx)))
            .on_action(cx.listener(|settings, _: &Back, window, cx| settings.go_back(window, cx)))
            .when_some(self.guide.clone(), |window, guide| {
                window.on_action(move |_: &Play, _, cx| guide.update(cx, |guide, cx| guide.play_or_pause(cx)))
            })
            .on_action(cx.listener(|settings, _: &FocusNext, window, cx| {
                settings.move_focus(Window::focus_next, window, cx);
            }))
            .on_action(cx.listener(|settings, _: &FocusPrevious, window, cx| {
                settings.move_focus(Window::focus_prev, window, cx);
            }))
            .child(titlebar::frame(window_content, window, cx))
            .child(forget_pointer())
    }
}

/// How far a page has to move so that `target` is in `view`, with a little space around it.
fn way_into_view(target: Bounds<Pixels>, view: Bounds<Pixels>) -> Pixels {
    const SPACE: Pixels = px(40.);
    let above = view.top() + SPACE - target.top();
    let below = target.bottom() + SPACE - view.bottom();
    if above > px(0.) { above } else { -below.max(px(0.)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_move_only_when_a_control_is_out_of_sight() {
        let view = Bounds::new(point(px(0.), px(100.)), size(px(400.), px(300.)));
        let way =
            |top: f32| way_into_view(Bounds::new(point(px(10.), px(top)), size(px(80.), px(30.))), view);
        assert_eq!(way(200.), px(0.));
        // 60 above the edge, and 40 of space below it.
        assert_eq!(way(40.), px(100.));
        assert_eq!(way(500.), px(-170.));
    }

    #[cfg(feature = "snapshots")]
    #[gpui::test]
    fn the_keyboard_works_after_its_button_went_away(cx: &mut gpui::TestAppContext) {
        let model = cx.update(Model::empty);
        cx.update(bind_keys);
        let shown = model.clone();
        let window =
            cx.open_window(size(px(880.), px(640.)), |window, cx| SettingsWindow::new(shown, window, cx));
        model.update(cx, |_, cx| cx.emit(Change::Problem("Something went wrong".into())));
        let cx = &mut gpui::VisualTestContext::from_window(*window, cx);
        // Backwards from the pages, the button that hides the message comes first.
        cx.simulate_keystrokes("shift-tab enter");
        cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
        let first = window.update(cx, |settings, _, _| (settings.problem.is_some(), settings.page)).unwrap();
        cx.simulate_keystrokes("ctrl-tab");
        let page = window.update(cx, |settings, _, _| settings.page).unwrap();
        assert!(!first.0 && first.1 != page, "{first:?} {page:?}");
    }

    #[cfg(feature = "snapshots")]
    #[gpui::test]
    fn a_change_that_is_not_saved_stays_in_sight(cx: &mut gpui::TestAppContext) {
        let model = cx.update(Model::empty);
        let shown = model.clone();
        let window =
            cx.open_window(size(px(880.), px(640.)), |window, cx| SettingsWindow::new(shown, window, cx));
        model.update(cx, |model, cx| model.demo_unsaved(cx));
        cx.run_until_parked();
        // Other problems are gone after a while.
        assert!(window.update(cx, |settings, _, _| settings.problem.is_none()).unwrap());
        assert!(window.update(cx, |settings, _, cx| settings.render_problem(cx).is_some()).unwrap());
    }

    #[cfg(feature = "snapshots")]
    #[gpui::test]
    fn the_guide_is_in_front_of_a_page_until_somebody_goes_back(cx: &mut gpui::TestAppContext) {
        let model = cx.update(Model::empty);
        cx.update(bind_keys);
        let shown = model.clone();
        let window =
            cx.open_window(size(px(880.), px(640.)), |window, cx| SettingsWindow::new(shown, window, cx));
        let cx = &mut gpui::VisualTestContext::from_window(*window, cx);
        let show = |page, cx: &mut gpui::VisualTestContext| {
            window.update(cx, |settings, window, cx| settings.show(page, window, cx)).unwrap();
        };
        let state = |cx: &mut gpui::VisualTestContext| {
            let chapter =
                |settings: &SettingsWindow, cx: &App| Some(settings.guide.as_ref()?.read(cx).chosen());
            window.update(cx, |settings, _, cx| (settings.page, chapter(settings, cx))).unwrap()
        };
        show(SettingsPage::Recording, cx);
        assert!(!model.read_with(cx, |model, _| model.settings().general.guided));
        show(SettingsPage::Guide, cx);
        assert!(model.read_with(cx, |model, _| model.settings().general.guided));
        assert_eq!(state(cx), (SettingsPage::Recording, Some(0)));
        // It has an end on both sides, and the keys stay in it.
        cx.simulate_keystrokes("up down down space");
        assert_eq!(state(cx), (SettingsPage::Recording, Some(2)));
        cx.simulate_keystrokes(BACK);
        assert_eq!(state(cx), (SettingsPage::Recording, None));
        cx.simulate_keystrokes("down");
        assert_eq!(state(cx), (SettingsPage::Folders, None));
        // Whoever comes back wants to read on.
        show(SettingsPage::Guide, cx);
        assert_eq!(state(cx), (SettingsPage::Folders, Some(2)));
        show(SettingsPage::Folders, cx);
        assert_eq!(state(cx), (SettingsPage::Folders, None));
    }

    #[test]
    fn every_page_is_there_once() {
        for (index, entry) in PAGES.iter().enumerate() {
            assert!(PAGES[..index].iter().all(|other| other.page != entry.page), "{}", entry.title);
        }
        assert_eq!(entry(SettingsPage::Folders).title, "Folders");
    }
}
