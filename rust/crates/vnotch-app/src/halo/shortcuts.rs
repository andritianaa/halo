//! Halo's tools as icons of the notch's top bar, next to the notch's own pages.
use super::{
    runtime::{Command, Snapshot},
    tools::Section,
};
use crate::Result;
use image::GrayImage;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// How the choice is saved, as in `SUPPORTED_NAV_TAB_KEYS`; never rename one.
    pub key: &'static str,
    pub command: Command,
    pub name: &'static str,
}

const fn shortcut(key: &'static str, command: Command, name: &'static str) -> Shortcut {
    Shortcut { key, command, name }
}

const fn section(key: &'static str, section: Section, name: &'static str) -> Shortcut {
    shortcut(key, Command::Tools(Some(section)), name)
}

/// Every tool on offer, in the order of `SUPPORTED_NAV_TAB_KEYS` and of `nav_icons.png`.
pub const TOOLS: [Shortcut; 17] = [
    shortcut("Notes", Command::Notes, "module.notes"),
    shortcut("Screenshot", Command::Screenshot, "page.screenshot"),
    shortcut("FullScreenshot", Command::FullScreenshot, "page.full_shot"),
    shortcut("Video", Command::ToggleVideo, "page.video"),
    shortcut("FullVideo", Command::FullVideo, "page.full_video"),
    shortcut("Audio", Command::ToggleAudio, "page.audio"),
    shortcut("Color", Command::PickColor, "page.color"),
    shortcut("MouseSpotlight", Command::Spotlight, "page.spotlight"),
    section("ClipboardHistory", Section::Clipboard, "module.clipboard"),
    section("Productivity", Section::Productivity, "nav.productivity"),
    section("Resources", Section::Resources, "module.resources"),
    section("Activity", Section::Activity, "module.activity"),
    section("Images", Section::Images, "module.images"),
    section("Vault", Section::Vault, "module.vault"),
    section("Network", Section::Network, "module.netlimit"),
    section("WifiKeys", Section::WifiKeys, "module.wifikeys"),
    section("Accent", Section::Accent, "module.accent"),
];

impl Shortcut {
    /// The capture tools stop a recording under way.
    pub fn action(self, data: &Snapshot) -> Command {
        let captures = matches!(self.command, Command::Screenshot | Command::FullVideo);
        if captures && data.video.is_some() {
            Command::ToggleVideo
        } else {
            self.command
        }
    }

    pub fn recording(self, data: &Snapshot) -> bool {
        match self.command {
            Command::Screenshot | Command::ToggleVideo | Command::FullVideo => data.video.is_some(),
            Command::ToggleAudio => data.audio.is_some(),
            _ => false,
        }
    }
}

static ICONS: OnceLock<GrayImage> = OnceLock::new();

/// One filled glyph per tool, in cells of 20 units at four pixels each.
pub fn icons() -> Result<&'static GrayImage> {
    if let Some(icons) = ICONS.get() {
        return Ok(icons);
    }
    let rgba = image::load_from_memory(include_bytes!("nav_icons.png"))?.into_rgba8();
    let mask = GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        image::Luma([rgba.get_pixel(x, y)[3]])
    });
    Ok(ICONS.get_or_init(|| mask))
}

#[cfg(test)]
mod tests {
    use super::*;
    use halo_core::i18n;
    use vnotch_core::platform::nav_tabs::SUPPORTED_NAV_TAB_KEYS;

    #[test]
    fn tools_match_the_saved_keys_and_the_icons() -> Result<()> {
        let keys = TOOLS.map(|tool| tool.key);
        let first = crate::navigation::PAGES.len();
        assert_eq!(SUPPORTED_NAV_TAB_KEYS[first..], keys);
        let drawn: Vec<_> = include_str!("nav_icons.txt").split_whitespace().collect();
        assert_eq!(drawn[..keys.len()], keys);
        let size = (u32::try_from(drawn.len())? * 80, 80);
        assert_eq!(icons()?.dimensions(), size);
        Ok(())
    }

    #[test]
    fn tools_are_translated() {
        for tool in TOOLS {
            let name = i18n::t(i18n::Lang::Fr, tool.name);
            assert_ne!(name, tool.name, "{} is not translated", tool.key);
        }
    }

    #[test]
    fn a_recording_turns_its_tools_into_stop_buttons() {
        let data = Snapshot {
            video: Some(3),
            ..Snapshot::default()
        };
        let marked: Vec<_> = TOOLS.iter().filter(|tool| tool.recording(&data)).collect();
        assert_eq!(marked.len(), 3);
        for tool in marked {
            assert_eq!(tool.action(&data), Command::ToggleVideo);
        }
        assert_eq!(TOOLS[4].action(&Snapshot::default()), Command::FullVideo);
    }
}
