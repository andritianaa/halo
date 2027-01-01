//! Draws the notch page and every page of its tools to PNG files, with sample content:
//! `HALO_PREVIEW=<folder> Halo-tests.exe halo::preview --ignored`.
use super::{
    page::{Page, PageView, WIDTH},
    runtime::{Core, Snapshot, TaskLine},
    tools::{Input, Look, SECTIONS, Tools},
};
use crate::{Result, canvas::Target, clock::Clip, settings_editor::Section};
use halo_modules::{clipboard::Content, colorpicker::Rgb};
use image::RgbaImage;
use std::{path::Path, time::Duration};

/// Twice the size with `HALO_PREVIEW_DPI=192`.
fn dpi() -> u32 {
    std::env::var("HALO_PREVIEW_DPI")
        .ok()
        .and_then(|dpi| dpi.parse().ok())
        .unwrap_or(96)
}

/// The sample content is in French, or in English with `HALO_PREVIEW_LANG=en`.
fn say(french: &'static str, english: &'static str) -> &'static str {
    if std::env::var("HALO_PREVIEW_LANG").is_ok_and(|lang| lang == "en") {
        english
    } else {
        french
    }
}

fn lang() -> halo_core::i18n::Lang {
    if say("fr", "en") == "en" {
        halo_core::i18n::Lang::En
    } else {
        halo_core::i18n::Lang::Fr
    }
}

const OPT_IN: [&str; 5] = ["clipboard", "activity", "vault", "netlimit", "wifikeys"];

fn fill(core: &Core) {
    if let Some(tasks) = &core.modules.tasks {
        for text in [
            say("Relire la maquette", "Review the mock-up"),
            say("Appeler Camille", "Call Camille"),
            say("Publier la version 0.3", "Publish version 0.3"),
        ] {
            tasks.add(text, None, false);
        }
        let done = tasks.add(say("Trier les notes", "Sort the notes"), None, false);
        tasks.toggle(done);
        tasks.log_focus(25);
        tasks.log_focus(25);
    }
    if let Some(store) = &core.modules.clipboard {
        let picture = RgbaImage::from_fn(320, 200, |x, y| {
            image::Rgba([(x * 255 / 320) as u8, 90, (y * 255 / 200) as u8, 255])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        if picture.write_to(&mut png, image::ImageFormat::Png).is_ok() {
            let content = Content::Image {
                png: png.into_inner(),
                width: 320,
                height: 200,
            };
            store.record(content, "mspaint.exe");
        }
        for (text, app) in [
            ("cargo build --release", "WindowsTerminal.exe"),
            ("https://github.com/andritianaa/halo", "firefox.exe"),
            (
                say(
                    "Réunion jeudi à 14 h, salle bleue",
                    "Meeting on Thursday at 2 pm, blue room",
                ),
                "OUTLOOK.EXE",
            ),
            (
                say("12 rue des Lilas, 69003 Lyon", "12 Lilac Street, London"),
                "chrome.exe",
            ),
        ] {
            store.record(Content::Text(text.into()), app);
        }
        if let Some(entry) = store.list(say("Lilas", "Lil"), 1).first() {
            store.set_pinned(entry.id, true);
        }
    }
    if let Some(activity) = &core.modules.activity {
        let mut at = halo_modules::activity::day_start(0) + 60;
        for (app, minutes) in [("Code.exe", 74), ("firefox.exe", 38), ("Spotify.exe", 12)] {
            for _ in 0..minutes * 6 {
                activity.observe(at, Some((app, "")));
                at += 10;
            }
        }
        activity.flush(at);
    }
    core.modules.picker.update(|store| {
        for (r, g, b) in [
            (129, 140, 248),
            (235, 95, 85),
            (90, 200, 130),
            (250, 204, 21),
            (14, 165, 233),
        ] {
            store.push(Rgb(r, g, b));
        }
    });
}

fn notch_content() -> Snapshot {
    let task = |id, text: &str| TaskLine {
        id,
        text: text.into(),
    };
    Snapshot {
        ready: true,
        lang: lang(),
        cpu: 23.0,
        ram: 61.0,
        ram_text: say("9,8 / 16 Go", "9.8 / 16 GB").into(),
        wifi: Some(say("Maison", "Home").into()),
        battery: Some((82, false)),
        focus_running: true,
        focus_seconds: 1122,
        focus_progress: 0.25,
        sessions: 2,
        minutes: 50,
        tasks: vec![
            task(1, say("Relire la maquette", "Review the mock-up")),
            task(2, say("Appeler Camille", "Call Camille")),
            task(3, say("Publier la version 0.3", "Publish version 0.3")),
        ],
        pending: 3,
        ..Snapshot::default()
    }
}

fn notch_page(folder: &Path) -> Result<()> {
    let mut page = Page::default();
    page.update(notch_content());
    let (columns, rows) = (WIDTH as u32 * 2, 328 * 2);
    let mut image = RgbaImage::from_pixel(columns, rows, image::Rgba([0, 0, 0, 255]));
    let target = Target {
        clip: Clip {
            left: 0,
            top: 0,
            right: columns,
            bottom: rows,
        },
        image: &mut image,
        origin: (0.0, 0.0),
        scale: 2.0,
        opacity: 1.0,
    };
    PageView::new(192)?.draw(target, &page)?;
    image.save(folder.join("00-notch.png"))?;
    Ok(())
}

/// A song's cover: the bands of the site.
fn cover() -> RgbaImage {
    RgbaImage::from_fn(200, 200, |x, y| {
        let (x, y) = (f64::from(x) - 220.0, f64::from(y) - 220.0);
        image::Rgba(match (x.hypot(y) / 41.0) as u32 {
            0 | 1 => [255, 255, 255, 255],
            2 => [127, 216, 176, 255],
            3 => [79, 201, 138, 255],
            4 => [31, 157, 107, 255],
            5 => [18, 105, 74, 255],
            _ => [11, 59, 42, 255],
        })
    })
}

fn site_settings() -> vnotch_core::settings::NotchSettings {
    vnotch_core::settings::NotchSettings {
        has_seen_cpp26_notice: true,
        language: say("fr", "en").into(),
        nav_tab_order: "Media,FileShelf,Halo,Notes,Screenshot,Color,ClipboardHistory,Vault".into(),
        visible_nav_tabs: "Media,FileShelf,Halo,Notes,Screenshot,Color,ClipboardHistory,Vault"
            .into(),
        ..Default::default()
    }
}

/// A notch with a song playing.
fn playing() -> Result<crate::motion::MainView> {
    const SECOND: i64 = 10_000_000;
    let mut view = crate::motion::MainView::new(crate::Layout {
        island: false,
        widget: true,
    })?;
    view.load_settings(&site_settings());
    view.playback.update(vnotch_rust::sys::m10::MediaSnapshot {
        media_source: "Spotify".into(),
        track: say("Marée haute", "High Tide").into(),
        artist: say("Les Phares", "The Lighthouses").into(),
        album: say("Le port", "The Harbour").into(),
        playback_rate: 1.0,
        is_playing: true,
        is_seek_enabled: true,
        duration_ticks: 214 * SECOND,
        position_ticks: 78 * SECOND,
        ..Default::default()
    });
    view.music.update(&view.playback.snapshot, 500.0);
    view.playback.artwork.load_with_backdrop(cover(), 500.0)?;
    view.update_halo(notch_content());
    Ok(view)
}

const TIME: windows_sys::Win32::Foundation::SYSTEMTIME =
    windows_sys::Win32::Foundation::SYSTEMTIME {
        wYear: 2026,
        wMonth: 12,
        wDayOfWeek: 3,
        wDay: 30,
        wHour: 10,
        wMinute: 9,
        wSecond: 36,
        wMilliseconds: 0,
    };

/// The notch as the site shows it: a song playing, then the Halo tab.
fn site(folder: &Path) -> Result<()> {
    use crate::render::Renderer;
    use vnotch_core::platform::NotchView;
    let mut view = playing()?;
    let mut now = 2000.0;
    for (page, name) in [
        (NotchView::Compact, "site-compact.png"),
        (NotchView::Media, "site-media.png"),
        (NotchView::Halo, "site-halo.png"),
    ] {
        let mut notch = Renderer::new(192, false)?;
        view.navigate(page, now);
        let mut frame = view.frame(now + 100.0);
        // The cover and the text fade in over several frames.
        for step in 1..40 {
            frame = view.frame(100.0f64.mul_add(f64::from(step), now + 100.0));
            notch.draw(&frame, &TIME, &view)?;
        }
        notch.draw(&frame, &TIME, &view)?;
        notch.surface.save(folder.join(name))?;
        now += 6000.0;
    }
    Ok(())
}

/// Every place of the notch on a small, clear screen: closed, on its way, and open.
fn docks(folder: &Path) -> Result<()> {
    use super::dock::{SPOTS, floats};
    use crate::render::Renderer;
    use vnotch_core::platform::NotchView;
    use windows_sys::Win32::Foundation::RECT;
    let dpi = dpi();
    let pixels = |dip: u32| dip * dpi / 96;
    let (width, height) = (pixels(1000), pixels(620));
    let screen = RECT {
        right: width.cast_signed(),
        bottom: height.cast_signed(),
        ..Default::default()
    };
    let work = RECT {
        bottom: pixels(590).cast_signed(),
        ..screen
    };
    // The site only shows the notch that holds to its edge.
    let styles: &[&str] = if dpi > 96 { &[""] } else { &["", "island-"] };
    for style in styles {
        for (name, _) in SPOTS {
            let mut view = playing()?;
            let mut settings = site_settings();
            name.clone_into(&mut settings.notch_dock);
            settings.enable_dynamic_island_mode = !style.is_empty();
            view.load_settings(&settings);
            let mut notch = Renderer::new(dpi, floats(&settings))?;
            notch.configure(&settings);
            for step in 1..20 {
                let frame = view.frame(200.0f64.mul_add(f64::from(step), 600.0));
                notch.draw(&frame, &TIME, &view)?;
            }
            for (state, at) in [("closed", 5000.0), ("moving", 5110.0), ("open", 9000.0)] {
                if state == "moving" {
                    view.navigate(NotchView::Media, 5000.0);
                }
                let mut frame = view.frame(at);
                for step in 0..6 {
                    if state != "moving" {
                        frame = view.frame(f64::from(step).mul_add(60.0, at));
                    }
                    notch.draw(&frame, &TIME, &view)?;
                }
                if notch.redraws() {
                    notch.redraw_docked(&frame);
                }
                let shape = notch.shape(&frame);
                let place = shape.place(screen, work, f64::from(dpi) / 96.0);
                let picture = notch.output();
                let left = place.x - picture.width().cast_signed() / 2;
                let top = place.y - notch.pad().cast_signed();
                let mut sheet = RgbaImage::new(width, height);
                image::imageops::replace(&mut sheet, picture, left.into(), top.into());
                sheet.save(folder.join(format!("dock-{style}{name}-{state}.png")))?;
            }
        }
    }
    Ok(())
}

/// The transparent notch over `HALO_PREVIEW_DESKTOP`, a picture of a whole screen at twice the size.
fn glass(folder: &Path, desktop: &Path) -> Result<()> {
    use crate::{
        glass::{CpuLens, Placement, Plan, Plate},
        render::Renderer,
    };
    use vnotch_core::platform::NotchView;
    let screen = image::open(desktop)?.to_rgba8();
    let (width, height) = screen.dimensions();
    let mut view = playing()?;
    let mut settings = site_settings();
    settings.notch_style = "liquidglass".into();
    // "opacity,darkening", from 0 to 1.
    if let Ok(look) = std::env::var("HALO_PREVIEW_LOOK") {
        let (veil, dim) = look.split_once(',').ok_or("HALO_PREVIEW_LOOK")?;
        settings.liquid_glass.veil = veil.parse()?;
        settings.liquid_glass.dim = dim.parse()?;
    }
    let page = crate::settings_editor::Section::Skins;
    let mut window = crate::settings_view::SettingsView::new(dpi())?;
    window.reduced_motion = true;
    let mut editor = crate::settings_editor::Editor::new(&settings, page);
    // Its second half as well: the sliders are below the choice of the skin.
    for (name, scroll) in [("skin", 0.0), ("sliders", 330.0)] {
        editor.scroll = scroll;
        // Wine cannot draw this page.
        match window.draw(&editor) {
            Ok(()) => window
                .image
                .save(folder.join(format!("glass-{name}.png")))?,
            Err(error) => println!("{page:?}: {error}"),
        }
    }
    view.load_settings(&settings);
    let mut now = 2000.0;
    for (page, name) in [
        (NotchView::Compact, "closed"),
        (NotchView::Media, "media"),
        (NotchView::Halo, "halo"),
    ] {
        let mut notch = Renderer::new(192, false)?;
        notch.configure(&settings);
        view.navigate(page, now);
        let mut frame = view.frame(now + 100.0);
        for step in 1..40 {
            frame = view.frame(100.0f64.mul_add(f64::from(step), now + 100.0));
            notch.draw(&frame, &TIME, &view)?;
        }
        let placement = Placement {
            scale: 2.0,
            center: (width.cast_signed() / 2, 0),
            desktop: (0, 0, width.cast_signed(), height.cast_signed()),
            island: false,
        };
        let config = &settings.liquid_glass;
        let plan = Plan::new(&frame, config, placement)?;
        let (left, top, wide, high) = plan.source;
        let mut behind = Vec::with_capacity(plan.source_pixels()?);
        for y in top..top + high {
            for x in left..left + wide {
                let at =
                    |value: i32, size: u32| value.clamp(0, size.cast_signed() - 1).cast_unsigned();
                let [r, g, b, _] = screen.get_pixel(at(x, width), at(y, height)).0;
                behind.push(u32::from_le_bytes([b, g, r, 255]));
            }
        }
        let bgra = CpuLens::default().render(&plan, config, &behind)?;
        notch.set_glass(Some(Plate::from_bgra(&plan, config, bgra, false)?));
        notch.draw(&frame, &TIME, &view)?;
        let mut sheet = screen.clone();
        let start = (width - notch.surface.width()) / 2;
        for (x, y, over) in notch.surface.enumerate_pixels() {
            if start + x < width && y < height {
                let under = sheet.get_pixel_mut(start + x, y);
                let keep = 255 - u16::from(over[3]);
                for (channel, value) in under.0[..3].iter_mut().zip(&over.0[..3]) {
                    let below = u16::from(*channel) * keep / 255;
                    *channel = value.saturating_add(u8::try_from(below).unwrap_or(255));
                }
            }
        }
        sheet.save(folder.join(format!("glass-{name}.png")))?;
        now += 6000.0;
    }
    Ok(())
}

#[test]
#[ignore = "Writes pictures for people to look at"]
fn glass_pictures() -> Result<()> {
    let folder = std::env::var_os("HALO_PREVIEW").ok_or("HALO_PREVIEW is not set")?;
    let desktop =
        std::env::var_os("HALO_PREVIEW_DESKTOP").ok_or("HALO_PREVIEW_DESKTOP is not set")?;
    glass(Path::new(&folder), Path::new(&desktop))
}

#[test]
#[ignore = "Writes pictures for people to look at"]
fn dock_pictures() -> Result<()> {
    let folder = std::env::var_os("HALO_PREVIEW").ok_or("HALO_PREVIEW is not set")?;
    docks(Path::new(&folder))
}

/// The settings window and the notch as they come, to compare with.
fn originals(folder: &Path) -> Result<()> {
    use crate::{motion::MainView, render::Renderer, settings_view::SettingsView};
    let settings = vnotch_core::settings::NotchSettings {
        has_seen_cpp26_notice: true,
        language: say("fr", "en").into(),
        ..Default::default()
    };
    let editor =
        crate::settings_editor::Editor::new(&settings, crate::settings_editor::Section::Behavior);
    let mut window = SettingsView::new(dpi())?;
    window.reduced_motion = true;
    window.draw(&editor)?;
    window.image.save(folder.join("90-settings.png"))?;
    for (page, name) in crate::settings_editor::SECTIONS {
        if page.tool().is_none() {
            let editor = crate::settings_editor::Editor::new(&settings, page);
            let mut window = SettingsView::new(dpi())?;
            window.reduced_motion = true;
            // Wine cannot draw some of them.
            if let Err(error) = window.draw(&editor) {
                println!("{page:?}: {error}");
                continue;
            }
            let name = name.rsplit('.').next().unwrap_or(name);
            window.image.save(folder.join(format!("n-{name}.png")))?;
        }
    }
    // With two screens, the Appearance page lets you choose one.
    let mut editor =
        crate::settings_editor::Editor::new(&settings, crate::settings_editor::Section::Appearance);
    editor.devices.displays = vec![
        crate::devices::Display::sized("one", (1920, 1080), true),
        crate::devices::Display::sized("two", (2560, 1440), false),
    ];
    let mut window = SettingsView::new(dpi())?;
    window.reduced_motion = true;
    editor.scroll = 130.0;
    window.draw(&editor)?;
    window.image.save(folder.join("n-screens.png"))?;
    // The list of icons, while a shortcut is chosen.
    let mut editor =
        crate::settings_editor::Editor::new(&settings, crate::settings_editor::Section::Appearance);
    editor.notices.hotkeys = super::keys::first();
    editor.notices.hotkeys.asking = super::keys::run_of(crate::navigation::Tab::Page(
        vnotch_core::platform::NotchView::Timer,
    ))
    .map(|run| super::keys::Asking {
        run,
        label: Some(say("Appuyez sur les touches…", "Press the keys…").into()),
        note: None,
        take: false,
    });
    window.draw(&editor)?;
    editor.scroll = 1530.0;
    window.draw(&editor)?;
    window.image.save(folder.join("n-icons.png"))?;
    let mut editor =
        crate::settings_editor::Editor::new(&settings, crate::settings_editor::Section::Privacy);
    let mut window = SettingsView::new(dpi())?;
    window.reduced_motion = true;
    window.draw(&editor)?;
    editor.scroll = 760.0;
    window.draw(&editor)?;
    window.image.save(folder.join("n-privacy-dots.png"))?;
    let mut view = MainView::new(crate::Layout {
        island: false,
        widget: true,
    })?;
    let mut notch = Renderer::new(192, false)?;
    let time = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    let frame = view.frame(1000.0);
    notch.draw(&frame, &time, &view)?;
    notch.surface.save(folder.join("91-compact.png"))?;
    view.toggle(1000.0);
    view.frame(1100.0);
    let frame = view.frame(3000.0);
    notch.draw(&frame, &time, &view)?;
    notch.surface.save(folder.join("92-media.png"))?;
    const TEN: &str =
        "Media,Notes,Screenshot,Video,Color,ClipboardHistory,Halo,Vault,Timer,Network";
    // The same notch with another choice of icons, and a recording under way.
    let chosen = vnotch_core::settings::NotchSettings {
        nav_tab_order: TEN.into(),
        visible_nav_tabs: TEN.into(),
        hide_camera: true,
        ..settings
    };
    view.load_settings(&chosen);
    view.halo.data.video = Some(4);
    let frame = view.frame(9000.0);
    notch.draw(&frame, &time, &view)?;
    notch.surface.save(folder.join("93-chosen.png"))?;
    // The closed notch while the screen is being recorded.
    view.toggle(9100.0);
    view.frame(9200.0);
    view.halo.data.video = Some(16);
    let frame = view.frame(11000.0);
    notch.draw(&frame, &time, &view)?;
    notch.surface.save(folder.join("96-recording.png"))?;
    view.halo.data.video = None;
    view.toggle(11100.0);
    view.frame(11200.0);
    // Nothing plays: the greeting and its tools.
    view.update_halo(notch_content());
    let frame = view.frame(14000.0);
    notch.draw(&frame, &TIME, &view)?;
    notch.surface.save(folder.join("94-rest.png"))?;
    Ok(())
}

/// The bar the area selector shows, over a dimmed desktop.
fn capture_choice(folder: &Path) -> Result<()> {
    let say = |key| halo_core::i18n::t(lang(), key).to_string();
    let words = [
        "capture.kind.image",
        "capture.kind.video",
        "capture.fullscreen",
    ]
    .map(say);
    let hint = say("capture.region_hint");
    let [bar, help] =
        super::overlays::sample(2.0, (&words, &hint), super::overlays::Purpose::Video)?;
    let mut picture = RgbaImage::from_pixel(1400, 420, image::Rgba([86, 98, 110, 255]));
    for (part, top) in [(bar, 112), (help, 224)] {
        let left = i64::from((1400 - part.width()) / 2);
        image::imageops::overlay(&mut picture, &part, left, top);
    }
    picture.save(folder.join("95-capture.png"))?;
    Ok(())
}

/// `HALO_PREVIEW_SIZE=1200x900` draws the settings window at another size.
fn window_size() -> crate::settings_view::layout::Layout {
    let size = std::env::var("HALO_PREVIEW_SIZE").unwrap_or_default();
    let (width, height) = size.split_once('x').unwrap_or_default();
    let number = |text: &str| text.parse().unwrap_or(0.0);
    crate::settings_view::layout::Layout::new(number(width), number(height))
}

#[test]
#[ignore = "Writes pictures for people to look at"]
fn pictures() -> Result<()> {
    let folder = std::env::var_os("HALO_PREVIEW").ok_or("HALO_PREVIEW is not set")?;
    let folder = Path::new(&folder);
    notch_page(folder)?;
    capture_choice(folder)?;
    site(folder)?;
    originals(folder)?;
    let mut core = Core::open();
    core.config.lang = lang();
    core.enable(&OPT_IN);
    fill(&core);
    // Lets the system and resource monitors take a few real samples.
    for _ in 0..40 {
        core.tick();
        std::thread::sleep(Duration::from_millis(250));
    }
    let settings = vnotch_core::settings::NotchSettings {
        has_seen_cpp26_notice: true,
        language: say("fr", "en").into(),
        ..Default::default()
    };
    let mut editor = crate::settings_editor::Editor::new(&settings, Section::Behavior);
    let mut tools = Tools::new()?;
    for (index, page) in SECTIONS.into_iter().enumerate() {
        editor.section = Section::from_tool(page);
        let mut window = crate::settings_view::SettingsView::sized(dpi(), window_size())?;
        window.reduced_motion = true;
        // Drawn once to know where the page starts.
        window.draw(&editor)?;
        let look = Look {
            window: 0,
            scale: window.scale,
            layout: window.layout,
            top: crate::settings_view::CONTENT_TOP,
            accent: settings.accent_color.clone(),
            reduced: true,
            mirrored: false,
        };
        tools.handle(Input::Open(page, look), &mut core)?;
        tools.tick(&mut core)?;
        // The page has finished appearing by the second picture.
        std::thread::sleep(Duration::from_millis(250));
        tools.refresh();
        if page == super::tools::Section::Shortcuts {
            use super::keys::{Answer, Chord};
            // One shortcut waits for its keys, another one asks for those of a third.
            let used = Chord::parse("Ctrl+Alt+S").ok_or("shortcut")?;
            let place = |id| super::keys::KEYS.iter().position(|key| key.id == id);
            let (video, shot) = (place("Video"), place("Screenshot"));
            core.keys.record(4);
            core.keys.answer = video
                .zip(shot)
                .map(|(video, shot)| (video, Answer::Used(shot, used)));
            tools.refresh();
        }
        window.tool = tools.tick(&mut core)?;
        window.draw(&editor)?;
        let name = format!("{:02}-{page:?}.png", index + 1).to_lowercase();
        window.image.save(folder.join(name))?;
    }
    core.close();
    Ok(())
}

/// The home page with several pairs of elements, and the bar with few and many icons.
fn homes(folder: &Path) -> Result<()> {
    use super::dock::floats;
    use crate::render::Renderer;
    use vnotch_core::platform::{NotchView, nav_tabs::SUPPORTED_NAV_TAB_KEYS};
    // Name, first, second, when playing, icons, sound, page, room on the screen, place.
    type Case = (
        &'static str,
        [&'static str; 3],
        usize,
        bool,
        NotchView,
        f64,
        &'static str,
    );
    let media = NotchView::Media;
    let cases: &[Case] = &[
        (
            "default-rest",
            ["player", "clock", ""],
            8,
            false,
            media,
            920.0,
            "top",
        ),
        (
            "default-playing",
            ["player", "clock", ""],
            8,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "player-none",
            ["player", "none", ""],
            8,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "clock-calendar",
            ["clock", "calendar", "replace"],
            8,
            false,
            media,
            920.0,
            "top",
        ),
        (
            "clock-calendar-replace",
            ["clock", "calendar", "replace"],
            8,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "clock-calendar-add",
            ["clock", "calendar", "add"],
            8,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "tasks-sysmon",
            ["tasks", "sysmon", "replace"],
            3,
            false,
            media,
            920.0,
            "top",
        ),
        (
            "tasks-sysmon-add",
            ["tasks", "sysmon", "add"],
            3,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "weather-aiusage",
            ["weather", "aiusage", "replace"],
            10,
            false,
            media,
            920.0,
            "top",
        ),
        (
            "digital-wordclock-add",
            ["digitalclock", "wordclock", "add"],
            10,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "weather-none",
            ["weather", "none", "replace"],
            3,
            false,
            media,
            920.0,
            "top",
        ),
        (
            "icons-all",
            ["player", "clock", ""],
            24,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "icons-all-add",
            ["tasks", "calendar", "add"],
            24,
            true,
            media,
            920.0,
            "top",
        ),
        (
            "icons-all-small-screen",
            ["player", "clock", ""],
            24,
            true,
            media,
            600.0,
            "top",
        ),
        (
            "icons-all-halo",
            ["player", "clock", ""],
            24,
            true,
            NotchView::Halo,
            920.0,
            "top",
        ),
        (
            "icons-all-scrolled",
            ["player", "clock", ""],
            24,
            true,
            NotchView::AiUsage,
            500.0,
            "top",
        ),
        (
            "icons-all-timer",
            ["player", "clock", ""],
            24,
            true,
            NotchView::Timer,
            920.0,
            "top",
        ),
        (
            "icons-all-mixer",
            ["player", "clock", ""],
            24,
            true,
            NotchView::AudioMixer,
            920.0,
            "top",
        ),
        (
            "icons-all-usage",
            ["player", "clock", ""],
            24,
            true,
            NotchView::AiUsage,
            920.0,
            "top",
        ),
        (
            "icons-all-tray",
            ["player", "clock", ""],
            24,
            true,
            NotchView::Secondary,
            920.0,
            "top",
        ),
        (
            "icons-tray",
            ["player", "clock", ""],
            8,
            true,
            NotchView::Secondary,
            920.0,
            "top",
        ),
        (
            "icons-all-left",
            ["player", "clock", ""],
            24,
            true,
            media,
            920.0,
            "left",
        ),
        (
            "clock-tasks-right",
            ["clock", "tasks", "add"],
            10,
            true,
            media,
            920.0,
            "right",
        ),
        (
            "clock-tasks-bottom",
            ["clock", "tasks", "replace"],
            10,
            false,
            media,
            920.0,
            "bottom",
        ),
    ];
    for &(name, [first, second, when], icons, sound, page, room, place) in cases {
        let mut view = playing()?;
        if !sound {
            view.playback.update(Default::default());
            view.music.update(&view.playback.snapshot, 600.0);
        }
        view.tray.width = room;
        let settings = vnotch_core::settings::NotchSettings {
            home_first: first.into(),
            expanded_widget: second.into(),
            home_playing: when.into(),
            visible_nav_tabs: SUPPORTED_NAV_TAB_KEYS[..icons].join(","),
            hide_camera: icons < 5,
            notch_dock: place.into(),
            enable_weather: true,
            allow_online_weather: true,
            ..site_settings()
        };
        view.load_settings(&settings);
        view.update_halo(notch_content());
        let mut notch = Renderer::new(dpi(), floats(&settings))?;
        notch.configure(&settings);
        view.navigate(page, 2000.0);
        let mut frame = view.frame(2100.0);
        for step in 1..40 {
            frame = view.frame(100.0f64.mul_add(f64::from(step), 2100.0));
            notch.draw(&frame, &TIME, &view)?;
        }
        if notch.redraws() {
            notch.redraw_docked(&frame);
        }
        notch
            .output()
            .save(folder.join(format!("home-{name}.png")))?;
    }
    for (name, first) in [("player", "player"), ("clock", "clock")] {
        let settings = vnotch_core::settings::NotchSettings {
            home_first: first.into(),
            expanded_widget: "calendar".into(),
            visible_nav_tabs: SUPPORTED_NAV_TAB_KEYS.join(","),
            ..site_settings()
        };
        let mut editor = crate::settings_editor::Editor::new(&settings, Section::Appearance);
        let mut window = crate::settings_view::SettingsView::new(dpi())?;
        window.reduced_motion = true;
        for step in 0..2u32 {
            editor.scroll = f64::from(step).mul_add(250.0, 2520.0);
            window.draw(&editor)?;
            window
                .image
                .save(folder.join(format!("settings-{name}-{step}.png")))?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "Writes pictures for people to look at"]
fn home_pictures() -> Result<()> {
    let folder = std::env::var_os("HALO_PREVIEW").ok_or("HALO_PREVIEW is not set")?;
    homes(Path::new(&folder))
}

/// The playlists in Settings, over the audio files of `HALO_PREVIEW_MUSIC`, then in the notch.
#[test]
#[ignore = "Writes pictures for people to look at"]
fn playlist_pictures() -> Result<()> {
    use super::tools::Section as Page;
    let folder = std::env::var_os("HALO_PREVIEW").ok_or("HALO_PREVIEW is not set")?;
    let folder = Path::new(&folder);
    let sounds = std::env::var("HALO_PREVIEW_MUSIC")?;
    let mut core = Core::open();
    core.config.lang = lang();
    let settings = vnotch_core::settings::NotchSettings {
        has_seen_cpp26_notice: true,
        language: say("fr", "en").into(),
        ..Default::default()
    };
    let mut editor = crate::settings_editor::Editor::new(&settings, Section::Behavior);
    editor.section = Section::from_tool(Page::Playlists);
    let mut window = crate::settings_view::SettingsView::new(dpi())?;
    window.reduced_motion = true;
    window.draw(&editor)?;
    let look = Look {
        window: 0,
        scale: window.scale,
        layout: window.layout,
        top: crate::settings_view::CONTENT_TOP,
        accent: settings.accent_color.clone(),
        reduced: true,
        mirrored: false,
    };
    let mut tools = Tools::new()?;
    tools.handle(Input::Open(Page::Playlists, look), &mut core)?;
    let mut save = |tools: &mut Tools, core: &mut Core, name: &str| -> Result<()> {
        tools.refresh();
        tools.tick(core)?;
        std::thread::sleep(Duration::from_millis(250));
        tools.refresh();
        window.tool = tools.tick(core)?;
        window.draw(&editor)?;
        window.image.save(folder.join(name))?;
        Ok(())
    };
    save(&mut tools, &mut core, "playlists-1-empty.png")?;

    let music = core.modules.music.clone();
    super::playlists_page::add_folder(&mut core, Path::new(&sounds));
    save(&mut tools, &mut core, "playlists-2-reading.png")?;
    let (started, mut slowest) = (std::time::Instant::now(), Duration::ZERO);
    while music.scanning().running {
        std::thread::sleep(Duration::from_millis(20));
        let asked = std::time::Instant::now();
        music.library("a", 200);
        slowest = slowest.max(asked.elapsed());
    }
    println!(
        "read in {:?}, slowest answer {slowest:?}",
        started.elapsed()
    );
    let (tracks, all) = music.library("", 100);
    for track in &tracks {
        println!(
            "{} | {} | {:.0} s",
            track.title, track.artist, track.duration_s
        );
    }
    println!("{all} tracks");
    let files: Vec<_> = tracks.iter().map(|track| track.path.clone()).collect();
    for (name, count) in [
        (say("Pour travailler", "For work"), files.len()),
        (say("Dimanche matin", "Sunday morning"), 4),
        (say("Route", "Road"), 1),
    ] {
        let id = music.create_playlist(name).ok_or("playlist")?;
        music.add_to_playlist(id, &files[..count.min(files.len())]);
    }
    music.add_to_playlist(
        music.playlists()[0].id,
        &[Path::new(&sounds).join("parti.mp3")],
    );
    save(&mut tools, &mut core, "playlists-3-list.png")?;
    let first = music.playlists()[0].id;
    music.play_playlist(first);
    std::thread::sleep(Duration::from_millis(1500));
    let now = music.playing();
    println!(
        "playing {} at {:.1} s, no sound: {}",
        now.playing, now.position_s, now.no_sound
    );
    let mut windows = super::now_playing::NowPlaying::default();
    for step in 0..3 {
        windows.follow(&music);
        let now = music.playing();
        let title = now.track.map(|track| track.title);
        println!(
            "step {step}: {title:?} at {:.1} s, in Windows: {}",
            now.position_s,
            windows.shown()
        );
        music.next();
        std::thread::sleep(Duration::from_millis(700));
    }
    // Every format plays, and goes to the second asked for.
    for track in tracks.iter().take(12) {
        music.play_tracks(vec![track.clone()], 0, None);
        std::thread::sleep(Duration::from_millis(400));
        music.seek(60.0);
        std::thread::sleep(Duration::from_millis(900));
        windows.follow(&music);
        let now = music.playing();
        println!(
            "{:?}: {} at {:.1} s",
            track.path.file_name(),
            now.playing,
            now.position_s
        );
    }
    music.play_playlist(first);
    std::thread::sleep(Duration::from_millis(500));
    save(&mut tools, &mut core, "playlists-4-started.png")?;
    tools.state.music.show(Some(first));
    save(&mut tools, &mut core, "playlists-5-open.png")?;
    tools.handle(Input::Wheel(-1200), &mut core)?;
    save(&mut tools, &mut core, "playlists-6-add.png")?;
    tools.handle(Input::Close, &mut core)?;

    let mut data = super::playlists::Music::read(&music, &mut super::playlists::Cover::default());
    data.track = Some((tracks[0].title.clone(), tracks[0].artist.clone()));
    (data.list, data.playing, data.no_sound) = (Some(first), true, false);
    data.shuffle = true;
    let idle = super::playlists::Music {
        track: None,
        list: None,
        playing: false,
        shuffle: false,
        ..data.clone()
    };
    let mut many = data.clone();
    let lists = data.lists.iter().cycle().take(9).cloned();
    many.lists = std::sync::Arc::new(lists.collect());
    (many.repeat, many.playing) = (halo_modules::music::Repeat::One, false);
    let long = tracks.iter().max_by_key(|track| track.title.len());
    many.track = long.map(|track| (track.title.clone(), track.artist.clone()));
    let mut view = playing()?;
    let icons = "Media,Playlists,Halo,Notes,Screenshot,Color";
    view.load_settings(&vnotch_core::settings::NotchSettings {
        nav_tab_order: icons.into(),
        visible_nav_tabs: icons.into(),
        ..site_settings()
    });
    let mut notch = crate::render::Renderer::new(192, false)?;
    view.navigate(vnotch_core::platform::NotchView::Playlists, 2000.0);
    for (name, music) in [
        ("notch-1-playing", data.clone()),
        ("notch-2-idle", idle),
        ("notch-3-many", many),
        ("notch-4-none", super::playlists::Music::default()),
    ] {
        view.halo.data.music = music;
        // Over the second playlist, or the first arrow of a long list.
        view.lists
            .set_hover(&view.halo.data.music, Some((100.0, 140.0)));
        let mut frame = view.frame(2100.0);
        for step in 1..30 {
            frame = view.frame(100.0f64.mul_add(f64::from(step), 2100.0));
        }
        notch.draw(&frame, &TIME, &view)?;
        notch.surface.save(folder.join(format!("{name}.png")))?;
    }
    core.close();
    Ok(())
}

/// The open notch while Halo records, and the playlists with the picture of the track.
#[test]
#[ignore = "Writes pictures for people to look at"]
fn recording_pictures() -> Result<()> {
    let Some(folder) = std::env::var_os("HALO_PREVIEW").map(std::path::PathBuf::from) else {
        return Ok(());
    };
    let save = |name: &str, view: &mut crate::motion::MainView, now: f64| -> Result<()> {
        let mut notch = crate::render::Renderer::new(192, false)?;
        let mut frame = view.frame(now);
        for step in 1..30 {
            frame = view.frame(100.0f64.mul_add(f64::from(step), now));
        }
        notch.draw(&frame, &TIME, view)?;
        Ok(notch.surface.save(folder.join(format!("{name}.png")))?)
    };
    let data = |video, audio| Snapshot {
        video,
        audio,
        ..notch_content()
    };
    for (name, second, video, audio) in [
        ("rec-1-video", "clock", Some(76), None),
        ("rec-2-alone", "none", Some(76), None),
        ("rec-3-both", "calendar", Some(76), Some(9)),
        ("rec-4-audio", "calendar", None, Some(9)),
    ] {
        let mut view = playing()?;
        view.load_settings(&vnotch_core::settings::NotchSettings {
            expanded_widget: second.into(),
            nav_tab_order: "Media,Timer,Notes".into(),
            visible_nav_tabs: "Media,Timer,Notes".into(),
            ..site_settings()
        });
        view.toggle(1000.0);
        view.frame(1100.0);
        view.frame(3000.0);
        view.update_halo(data(video, audio));
        save(name, &mut view, 4000.0)?;
        view.update_halo(data(None, None));
        save(&format!("{name}-after"), &mut view, 9000.0)?;
    }
    let mut view = playing()?;
    view.navigate(vnotch_core::platform::NotchView::Playlists, 1000.0);
    let list = |id, name: &str| halo_modules::music::Playlist {
        id,
        name: name.into(),
        count: 13,
    };
    view.halo.data.music = super::playlists::Music {
        lists: std::sync::Arc::new(vec![list(1, say("Soirée", "Evening")), list(2, "Jazz")]),
        list: Some(1),
        track: Some((
            view.playback.snapshot.track.clone(),
            view.playback.snapshot.artist.clone(),
        )),
        playing: true,
        ..Default::default()
    };
    save("list-cover", &mut view, 2000.0)
}
