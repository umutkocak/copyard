//! Draws the interface into PNG files without showing a window:
//! `cargo run -p copyard --features snapshots -- --snapshots <folder> [part of a name]`.
//!
//! For work on the design, and to check that a change did not break a view. The glass comes
//! from the operating system and is missing here; next to every picture a JSON file says
//! where it belongs.

pub mod demo;
mod exchange;
mod film;
mod find;
mod floating;
mod guide;
mod island;
mod pieces;
mod settings;
mod shot;

use std::{
    collections::VecDeque,
    path::PathBuf,
    thread::{self, JoinHandle},
    time::Duration,
};

use copyard_core::{
    Kind, Store,
    settings::{Accent, Density, PanelView, Settings, ThemeMode},
};
use copyard_platform::window::{Frame, Native};
use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, Entity, Global, Point, Render, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, px, size,
};

use crate::{
    clip::actions::Act,
    model::{Model, lent::Lent, worker::Worker},
    theme::{self, ActiveTheme},
    ui::lens::{Backdrop, Lens},
};

type Error = Box<dyn std::error::Error>;

/// One picture: a name, a window size and what to do with the view before drawing it.
struct Scene<V: 'static> {
    name: &'static str,
    size: (f32, f32),
    settings: fn(&mut Settings),
    prepare: fn(&mut V, &mut Window, &mut Context<V>),
}

pub fn run(dir: PathBuf, only: Option<String>, cx: &mut App) {
    cx.spawn(async move |cx: &mut AsyncApp| {
        let drawn = draw_all(&dir, only.as_deref(), cx).await;
        let drawn = drawn.and_then(|()| cx.update(|cx| cx.default_global::<Packing>().finish(0)));
        remove_scratch(cx).await;
        if let Err(error) = drawn {
            eprintln!("snapshots failed: {error}");
            std::process::exit(1);
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// Where the invented histories are while they are drawn.
fn scratch() -> PathBuf {
    std::env::temp_dir().join(format!("copyard-snapshots-{}", std::process::id()))
}

/// The clip threads close their files a moment after the last window is gone.
async fn remove_scratch(cx: &mut AsyncApp) {
    for _ in 0..40 {
        if !scratch().exists() || std::fs::remove_dir_all(scratch()).is_ok() {
            return;
        }
        cx.background_executor().timer(Duration::from_millis(50)).await;
    }
    eprintln!("left behind: {}", scratch().display());
}

async fn draw_all(dir: &std::path::Path, only: Option<&str>, cx: &mut AsyncApp) -> Result<(), Error> {
    std::fs::create_dir_all(dir)?;
    if only == Some("clips") {
        // Not a picture, but the clips in them, for pictures of the phone.
        return Ok(demo::fill(&mut Store::open(&dir.join("clips"))?)?);
    }
    if only.is_some_and(|only| only.starts_with("film")) {
        return film::draw_all(dir, only, cx).await;
    }
    cx.update(|cx| cx.set_reduce_motion(true));
    if only == Some("moving") {
        return draw_moving(dir, cx).await;
    }
    for dark in [false, true] {
        for scene in panel_scenes() {
            draw(&scene, dark, dir, only, crate::panel::Panel::new, cx).await?;
        }
        for scene in settings::scenes() {
            draw(&scene, dark, dir, only, crate::settings::SettingsWindow::new, cx).await?;
        }
        for scene in exchange::scenes() {
            draw(&scene, dark, dir, only, crate::settings::SettingsWindow::new, cx).await?;
        }
        guide::draw_all(dir, dark, only, cx).await?;
        for scene in shot::scenes() {
            draw(&scene, dark, dir, only, crate::shot::demo::Overlay::demo, cx).await?;
        }
        for scene in floating::scenes() {
            draw(&scene, dark, dir, only, crate::floating::demo::Desk::new, cx).await?;
        }
        // Its pictures show movements at moments of their choice.
        cx.update(|cx| cx.set_reduce_motion(false));
        for scene in island::scenes() {
            draw(&scene, dark, dir, only, crate::island::demo::Film::new, cx).await?;
        }
        cx.update(|cx| cx.set_reduce_motion(true));
    }
    Ok(())
}

async fn draw<V: Render + HasPanes>(
    scene: &Scene<V>,
    dark: bool,
    dir: &std::path::Path,
    only: Option<&str>,
    build: fn(Entity<Model>, &mut Window, &mut Context<V>) -> V,
    cx: &mut AsyncApp,
) -> Result<(), Error> {
    let name = format!("{}-{}", scene.name, if dark { "dark" } else { "light" });
    if only.is_some_and(|only| !name.contains(only)) {
        return Ok(());
    }
    let window = open(scene, &name, dark, build, cx).await?;
    settle(window, cx).await?;
    save(window, &name, dir, cx)?;
    window.update(cx, |_, window, _| window.remove_window())?;
    Ok(())
}

/// A hidden window with the view as the scene wants it.
async fn open<V: Render + HasPanes>(
    scene: &Scene<V>,
    name: &str,
    dark: bool,
    build: fn(Entity<Model>, &mut Window, &mut Context<V>) -> V,
    cx: &mut AsyncApp,
) -> Result<WindowHandle<V>, Error> {
    let (width, height) = scene.size;
    let mut settings = Settings::default();
    settings.appearance.theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
    (scene.settings)(&mut settings);
    let model = cx.update(|cx| {
        theme::apply(&settings.appearance, cx.window_appearance(), true, cx);
        demo_model(name, settings, cx)
    })?;
    let opened = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                Point::default(),
                size(px(width), px(height)),
            ))),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| cx.new(|cx| build(model, window, cx)))
    });
    let window = opened.await?;
    // Popups without a position get a size of the system's choice. GPUI would also give them the
    // keyboard when it changes the size, and somebody may be working in another window.
    let (native, scale) = window.update(cx, |_, window, _| {
        let scale = window.scale_factor();
        (Native::new(window, scale), scale)
    })?;
    let native = native.ok_or("a window without a handle")?;
    native.make_panel();
    let [width, height] = [width, height].map(|side| (side * scale).round() as i32);
    native.place(Frame { x: 0, y: 0, width, height });
    window.update(cx, scene.prepare)?;
    Ok(window)
}

/// Draws until nothing changes any more. Pictures are decoded in the background, and lists
/// measure themselves in one frame and are right in the next.
async fn settle<V: Render + HasPanes>(window: WindowHandle<V>, cx: &mut AsyncApp) -> Result<(), Error> {
    let mut frames = 0;
    while frames < 4 || (frames < 60 && window.update(cx, |view, _, cx| view.is_loading(cx))?) {
        frames += 1;
        cx.background_executor().timer(Duration::from_millis(60)).await;
        draw_frame(window, cx)?;
    }
    Ok(())
}

fn draw_frame<V: Render>(window: WindowHandle<V>, cx: &mut AsyncApp) -> Result<(), Error> {
    // Through the handle without a type, because drawing updates the view.
    gpui::AnyWindowHandle::from(window).update(cx, |_, window, cx| window.draw(cx).clear(cx))?;
    Ok(())
}

fn save<V: Render + HasPanes>(
    window: WindowHandle<V>,
    name: &str,
    dir: &std::path::Path,
    cx: &mut AsyncApp,
) -> Result<(), Error> {
    let (image, panes) = window.update(cx, |view, window, _| (window.render_to_image(), view.panes()))?;
    let (image, path) = (image?, dir.join(format!("{name}.png")));
    cx.update(|cx| cx.default_global::<Packing>().add(move || image.save(path)))?;
    std::fs::write(dir.join(format!("{name}.json")), panes)?;
    println!("{name}");
    Ok(())
}

/// Pictures on their way into their files. To pack one takes longer than to draw it, so that happens
/// beside the drawing, and several times at once.
#[derive(Default)]
struct Packing(VecDeque<JoinHandle<image::ImageResult<()>>>);

impl Global for Packing {}

impl Packing {
    fn add(&mut self, pack: impl FnOnce() -> image::ImageResult<()> + Send + 'static) -> Result<(), Error> {
        let processors = thread::available_parallelism().map_or(1, |count| count.get());
        self.finish(processors / 3)?;
        self.0.push_back(thread::spawn(pack));
        Ok(())
    }

    /// Waits until no more than this many are left.
    fn finish(&mut self, left: usize) -> Result<(), Error> {
        while self.0.len() > left
            && let Some(oldest) = self.0.pop_front()
        {
            oldest.join().map_err(|_| "a picture could not be packed")??;
        }
        Ok(())
    }
}

/// The wallpaper of the README behind a window, for glass that bends light. The picture of the window
/// itself has nothing behind it.
fn wallpaper(window: &Window, dark: bool) -> Option<Lens> {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/images/wallpaper.webp");
    let (width, height) = physical_size(window);
    let wall = image::open(file).ok()?.resize_to_fill(width, height, image::imageops::FilterType::Triangle);
    let wall = wall.to_rgb8();
    let dimmed = |part: u8| if dark { (u16::from(part) * 55 / 100) as u8 } else { part };
    lens_over(&wall, 0, window, dimmed)
}

fn physical_size(window: &Window) -> (u32, u32) {
    let (size, scale) = (window.bounds().size, window.scale_factor());
    let [width, height] = [size.width, size.height].map(|side| (f32::from(side) * scale).round() as u32);
    (width, height)
}

/// What a window sees that lies on a picture, this far from its left edge.
fn lens_over(
    wall: &image::RgbImage,
    left: u32,
    window: &Window,
    dimmed: impl Fn(u8) -> u8 + Copy,
) -> Option<Lens> {
    let (width, height) = physical_size(window);
    let part = image::imageops::crop_imm(wall, left, 0, width, height).to_image();
    let pixels = part.pixels().flat_map(|color| {
        let [red, green, blue] = color.0.map(dimmed);
        [blue, green, red, 255]
    });
    let frame = Frame { x: left as i32, y: 0, width: width as i32, height: height as i32 };
    Some(Lens::new(Backdrop::new(frame, pixels.collect())?, window.scale_factor()))
}

/// The panel on its way over the picture in `COPYARD_WALL`, one file for each step, to see how its glass
/// bends what is behind it.
async fn draw_moving(dir: &std::path::Path, cx: &mut AsyncApp) -> Result<(), Error> {
    const STEPS: u32 = 48;
    let wall = image::open(std::env::var("COPYARD_WALL")?)?.to_rgb8();
    let scene: PanelScene = Scene {
        name: "moving",
        size: (1078., 716.),
        settings: |settings| settings.appearance.liquid = true,
        prepare: |panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx),
    };
    let window = open(&scene, "moving", true, crate::panel::Panel::new, cx).await?;
    settle(window, cx).await?;
    for step in 0..STEPS {
        // There and back, slowly at both ends.
        let share = (1. - (step as f32 / STEPS as f32 * std::f32::consts::TAU).cos()) / 2.;
        window.update(cx, |panel, window, cx| {
            let left = (share * (wall.width() - physical_size(window).0) as f32) as u32;
            panel.panes().clone().set_lens(lens_over(&wall, left, window, |part| part), cx);
            println!("moving-{step:02} {left}");
            cx.notify();
        })?;
        draw_frame(window, cx)?;
        let image = window.update(cx, |_, window, _| window.render_to_image())??;
        image.save(dir.join(format!("moving-{step:02}.png")))?;
    }
    window.update(cx, |_, window, _| window.remove_window())?;
    Ok(())
}

trait HasPanes {
    /// Where the view wants glass, as JSON.
    fn panes(&self) -> String;

    /// Whether a picture in it is still being read.
    fn is_loading(&self, cx: &App) -> bool;

    /// How the pointer looks: an arrow, a cross or a beam.
    fn sign(&self) -> &'static str {
        "arrow"
    }
}

impl HasPanes for crate::panel::Panel {
    fn panes(&self) -> String {
        crate::panel::Panel::panes(self).as_json()
    }

    fn is_loading(&self, cx: &App) -> bool {
        self.demo_is_loading(cx)
    }
}

fn demo_model(name: &str, settings: Settings, cx: &mut App) -> Result<Entity<Model>, Error> {
    let dir = scratch().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = Store::open(&dir)?;
    demo::fill(&mut store)?;
    if name.contains("suggest") {
        demo::add_recipe(&mut store)?;
    }
    let reader = Store::open_reader(&dir)?;
    let lent = Lent::new(dir.join("lent"));
    let (worker, events) = Worker::start(store, settings.clone(), lent, |_| None)?;
    Ok(cx.new(|cx| Model::new(settings, None, None, reader, worker, events, cx)))
}

type PanelScene = Scene<crate::panel::Panel>;

fn panel_scenes() -> Vec<PanelScene> {
    let mut scenes = hybrid_scenes();
    scenes.extend(compact_scenes());
    scenes.extend(pieces::scenes());
    scenes.extend(find::scenes());
    scenes
}

fn hybrid_scenes() -> Vec<PanelScene> {
    const HYBRID: (f32, f32) = (1078., 716.);
    let plain: fn(&mut Settings) = |_| {};
    let scene = |name, settings, prepare| Scene { name, size: HYBRID, settings, prepare };
    vec![
        scene("hybrid", plain, |panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx)),
        scene(
            "hybrid-first",
            |settings| settings.general.welcomed = true,
            |panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx),
        ),
        scene(
            "hybrid-liquid",
            |settings| settings.appearance.liquid = true,
            |panel, window, cx| {
                panel.demo_open(PanelView::Hybrid, window, cx);
                panel.panes().clone().set_lens(wallpaper(window, cx.theme().dark), cx);
            },
        ),
        scene("hybrid-suggest", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_suggest("Recipes", cx);
        }),
        scene("hybrid-code", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose(Kind::Code, cx);
        }),
        scene("hybrid-image", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose(Kind::Image, cx);
        }),
        scene("hybrid-color", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose(Kind::Color, cx);
        }),
        scene("hybrid-files", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose(Kind::Files, cx);
        }),
        scene("hybrid-secret", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose_first(|row| row.sensitive, cx);
        }),
        scene("hybrid-page", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose_text("Galata Tower", cx);
        }),
        scene("hybrid-site", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_search("wikipedia", window, cx);
        }),
        scene("hybrid-search", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_search("store", window, cx);
        }),
        scene("hybrid-nothing", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_folder("Recipes", cx);
            panel.demo_search("umbrella", window, cx);
        }),
        scene("hybrid-folder", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_folder("Work", cx);
        }),
        scene(
            "hybrid-marked",
            |settings| settings.capture.paused = true,
            |panel, window, cx| {
                panel.demo_open(PanelView::Hybrid, window, cx);
                panel.demo_steps(1, false, cx);
                panel.demo_steps(2, true, cx);
            },
        ),
        scene("hybrid-actions", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_actions(window, cx);
        }),
        scene("hybrid-one-by-one", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose_text("Region", cx);
            panel.demo_actions(window, cx);
        }),
        scene("hybrid-stack", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_stack(false, cx);
        }),
        scene("hybrid-stack-asleep", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_stack(true, cx);
        }),
        scene("hybrid-damaged", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_damaged(cx);
        }),
        scene("hybrid-more", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_more(window, cx);
        }),
        scene("hybrid-edit", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_choose(Kind::Code, cx);
            panel.demo_act(Act::Edit, window, cx);
        }),
        scene("hybrid-move", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_act(Act::Move, window, cx);
        }),
        scene(
            "hybrid-lines",
            |settings| settings.panel.density = Density::OneLine,
            |panel, window, cx| {
                panel.demo_open(PanelView::Hybrid, window, cx);
            },
        ),
        scene(
            "hybrid-large",
            |settings| settings.panel.density = Density::Roomy,
            |panel, window, cx| {
                panel.demo_open(PanelView::Hybrid, window, cx);
            },
        ),
        scene(
            "hybrid-berry",
            |settings| settings.appearance.accent = Accent::Berry,
            |panel, window, cx| {
                panel.demo_open(PanelView::Hybrid, window, cx);
            },
        ),
        scene("hybrid-deleted", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_act(Act::Delete, window, cx);
        }),
        scene("hybrid-unsaved", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_unsaved(cx);
        }),
    ]
}

fn compact_scenes() -> Vec<PanelScene> {
    const COMPACT: (f32, f32) = (784., 602.);
    let plain: fn(&mut Settings) = |_| {};
    let scene = |name, settings, prepare| Scene { name, size: COMPACT, settings, prepare };
    vec![
        scene("compact", plain, |panel, window, cx| panel.demo_open(PanelView::Compact, window, cx)),
        scene(
            "compact-first",
            |settings| settings.general.welcomed = true,
            |panel, window, cx| panel.demo_open(PanelView::Compact, window, cx),
        ),
        scene("compact-further-down", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_steps(12, false, cx);
        }),
        scene("compact-folder", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_folder("Work", cx);
            panel.demo_go_in(window, cx);
        }),
        scene("compact-inner", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_folder("Work", cx);
            // Into the flyout, then into the first folder in it.
            panel.demo_go_in(window, cx);
            panel.demo_go_in(window, cx);
        }),
        scene("compact-preview", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_choose(Kind::Image, cx);
            panel.demo_preview(cx);
        }),
        scene("compact-code", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_choose(Kind::Code, cx);
            panel.demo_preview(cx);
        }),
        scene("compact-page", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_choose_first(|row| row.site.is_some(), cx);
            panel.demo_preview(cx);
        }),
        scene("compact-paste-as", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_choose(Kind::Text, cx);
            panel.demo_paste_as(window, cx);
        }),
        scene("compact-stack-asleep", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_stack(true, cx);
        }),
        scene("compact-damaged", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_damaged(cx);
        }),
        scene("compact-search", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_search("in", window, cx);
        }),
        scene("compact-nothing", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_search("umbrella", window, cx);
        }),
        scene("compact-unsaved", plain, |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_unsaved(cx);
        }),
        scene(
            "compact-marked",
            |settings| settings.capture.paused = true,
            |panel, window, cx| {
                panel.demo_open(PanelView::Compact, window, cx);
                panel.demo_steps(2, true, cx);
            },
        ),
    ]
}
