//! The pages of the settings window at sizes other than the smallest one.
use super::*;
use crate::settings_editor::{Choice, SECTIONS};
use vnotch_core::settings::NotchSettings;

fn data() -> NotchSettings {
    NotchSettings {
        has_seen_cpp26_notice: true,
        ..Default::default()
    }
}

/// The shortcut of an icon while it is chosen, for the pictures.
fn asking(state: &str) -> Option<crate::halo::keys::Asking> {
    let used = state == "used";
    let run = crate::halo::keys::run_of(crate::navigation::Tab::Tool(5))?;
    Some(crate::halo::keys::Asking {
        run,
        label: Some(
            if used {
                "Use it here"
            } else {
                "Press the keys…"
            }
            .into(),
        ),
        note: used.then(|| "“Capture an area” already uses Ctrl + Alt + S.".into()),
        take: used,
    })
}

fn view(dpi: u32, layout: Layout) -> Result<SettingsView> {
    let mut view = SettingsView::sized(dpi, layout)?;
    view.reduced_motion = true;
    Ok(view)
}

/// Rows written with plain numbers instead of `self.wide(...)` stay narrow; this finds them.
#[test]
fn every_control_follows_the_width_of_the_window() -> Result<()> {
    for layout in [Layout::new(1000.0, 900.0), Layout::new(1920.0, 1040.0)] {
        let more = layout.wide(0.0) + layout.shift();
        for (page, name) in SECTIONS {
            let editor = Editor::new(&data(), page);
            let (mut small, mut large) = (view(96, Layout::default())?, view(96, layout)?);
            // Wine cannot draw some of the pages.
            if small.draw(&editor).is_err() {
                continue;
            }
            large.draw(&editor)?;
            for (rect, action) in &small.hits {
                let right = rect[0] + rect[2];
                // Not the menu, the header, the footer or the scrollbar.
                let card = (209.0..840.0).contains(&rect[0])
                    && (CONTENT_TOP..CONTENT_END).contains(&rect[1]);
                if !card || right < 780.0 {
                    continue;
                }
                let found = large.hits.iter().any(|(wide, other)| {
                    std::mem::discriminant(other) == std::mem::discriminant(action)
                        && (wide[0] + wide[2] - right - more).abs() < 0.01
                });
                assert!(found, "{name}: {rect:?} does not follow the width");
            }
        }
    }
    Ok(())
}

#[test]
fn a_resized_window_is_the_same_as_a_new_one() -> Result<()> {
    let editor = Editor::new(&data(), Section::Behavior);
    let layout = Layout::new(1300.0, 850.0);
    let mut resized = view(120, Layout::default())?;
    resized.draw(&editor)?;
    resized.resize(layout)?;
    resized.draw(&editor)?;
    let mut fresh = view(120, layout)?;
    fresh.draw(&editor)?;
    assert!(resized.image == fresh.image);
    let rects = |view: &SettingsView| view.hits.iter().map(|hit| hit.0).collect::<Vec<_>>();
    assert_eq!(rects(&resized), rects(&fresh));
    resized.resize(Layout::default())?;
    resized.draw(&editor)?;
    let mut first = view(120, Layout::default())?;
    first.draw(&editor)?;
    assert!(resized.image == first.image);
    Ok(())
}

#[test]
fn a_taller_window_scrolls_less() -> Result<()> {
    let editor = Editor::new(&data(), Section::Appearance);
    let mut window = view(96, Layout::default())?;
    window.draw(&editor)?;
    let before = window.max_scroll;
    window.resize(Layout::new(880.0, 1010.4))?;
    window.draw(&editor)?;
    assert!((before - window.max_scroll - 300.0).abs() < 0.01);
    Ok(())
}

#[test]
#[ignore = "Writes pictures for people to look at"]
fn pictures() -> Result<()> {
    let folder = std::env::var("HALO_PREVIEW")?;
    let dpi = std::env::var("HALO_PREVIEW_DPI")
        .ok()
        .and_then(|dpi| dpi.parse().ok())
        .unwrap_or(96);
    let sizes = std::env::var("HALO_PREVIEW_SIZE").unwrap_or_else(|_| "880x710".into());
    for size in sizes.split(',') {
        let (width, height) = size.split_once('x').ok_or("HALO_PREVIEW_SIZE")?;
        let layout = Layout::new(width.parse()?, height.parse()?);
        let save = |window: &SettingsView, name: &str| -> Result<()> {
            // On a grey desktop, to see the corners and the shadow.
            let (w, h) = window.image.dimensions();
            let mut picture = RgbaImage::from_pixel(w, h, Rgba([110, 118, 128, 255]));
            image::imageops::overlay(&mut picture, &window.image, 0, 0);
            Ok(picture.save(format!("{folder}/{size}-{name}.png"))?)
        };
        for (page, name) in SECTIONS {
            if page.tool().is_some() {
                continue;
            }
            let name = name.rsplit('.').next().unwrap_or(name);
            let mut editor = Editor::new(&data(), page);
            editor.notices.hotkeys = crate::halo::keys::first();
            if let Ok(state) = std::env::var("HALO_PREVIEW_KEYS") {
                editor.notices.hotkeys.asking = asking(&state);
            }
            let mut window = view(dpi, layout)?;
            for part in 0..4 {
                if let Err(error) = window.draw(&editor) {
                    println!("{page:?}: {error}");
                    break;
                }
                save(&window, &format!("{name}-{part}"))?;
                if editor.scroll >= window.max_scroll {
                    break;
                }
                editor.scroll =
                    (editor.scroll + layout.content_end() - 140.0).min(window.max_scroll);
            }
        }
        let mut editor = Editor::new(&data(), Section::Spotlight);
        let mut window = view(dpi, layout)?;
        window.draw(&editor)?;
        editor.edit(
            crate::settings_editor::Action::Dropdown(Choice::Opening),
            0.0,
        );
        window.draw(&editor)?;
        save(&window, "dropdown")?;
        editor.input.dropdown = None;
        for (query, name) in [("a", "search"), ("zzzzqq", "nothing")] {
            editor.input.query = query.into();
            if let Err(error) = window.draw(&editor) {
                println!("{name}: {error}");
                continue;
            }
            save(&window, name)?;
        }
    }
    Ok(())
}
