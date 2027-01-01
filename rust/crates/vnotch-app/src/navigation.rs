//! MainWindow.NavTabs.cs uses the same ordered slots for rendering, input and persistence.

use super::motion::{Curve, ValueTween, mix, progress};
use vnotch_core::platform::{
    NotchView,
    nav_tabs::{
        SUPPORTED_NAV_TAB_KEYS, calculate_neighbor_offset, calculate_target_slot_hysteresis,
        parse_unique_tokens, resolve_full_nav_tab_order,
    },
};
use vnotch_core::settings::NotchSettings;

const PITCH: f64 = 26.0;
/// From the left of the notch to the middle of the first icon.
const START: f64 = 25.0;
const HALF: f64 = PITCH / 2.0;
pub const TABS: usize = SUPPORTED_NAV_TAB_KEYS.len();
/// The tabs that open a page. The others, after them, are Halo's tools.
pub const PAGES: [NotchView; 8] = [
    NotchView::Media,
    NotchView::Secondary,
    NotchView::Timer,
    NotchView::AudioMixer,
    NotchView::Camera,
    NotchView::AiUsage,
    NotchView::Halo,
    NotchView::Playlists,
];
/// Their names, in `Locales`.
pub const PAGE_NAMES: [&str; PAGES.len()] = [
    "nav.media",
    "nav.clipboard",
    "nav.timer",
    "nav.audio",
    "nav.camera",
    "nav.aiUsage",
    "nav.halo",
    "nav.playlists",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_lends_the_icon_that_stops_it() {
        let data = |video, audio| crate::halo::runtime::Snapshot {
            video,
            audio,
            ..Default::default()
        };
        let mut tabs = Navigation::new(&NotchSettings {
            visible_nav_tabs: "Media,Timer".into(),
            ..Default::default()
        });
        let usual = tabs.tabs();
        tabs.lend(&data(Some(3), None));
        assert_eq!(tabs.tabs().len(), usual.len() + 1);
        assert!(tabs.tabs().contains(&Tab::Tool(3)));
        tabs.lend(&data(Some(3), Some(1)));
        assert!(tabs.tabs().contains(&Tab::Tool(5)));
        tabs.lend(&data(None, None));
        assert_eq!(tabs.tabs(), usual);
        // The capture icon already stops a video.
        let mut tabs = Navigation::new(&NotchSettings {
            visible_nav_tabs: "Media,Screenshot".into(),
            ..Default::default()
        });
        let usual = tabs.tabs();
        tabs.lend(&data(Some(3), None));
        assert_eq!(tabs.tabs(), usual);
    }

    #[test]
    fn legacy_settings_filter_tabs_and_preserve_hidden_order() {
        let settings = NotchSettings {
            nav_tab_order: "timer,secondary,Timer,Media,invalid".into(),
            visible_nav_tabs: "Timer,AudioMixer,Camera".into(),
            hide_camera: true,
            ..Default::default()
        };
        let mut tabs = Navigation::new(&settings);
        assert_eq!(tabs.hit((25.0, 14.0)), Some(Tab::Page(NotchView::Timer)));
        assert_eq!(tabs.hit((51.0, 14.0)), Some(Tab::Page(NotchView::Media)));
        assert_eq!(
            tabs.hit((77.0, 14.0)),
            Some(Tab::Page(NotchView::AudioMixer))
        );
        assert_eq!(tabs.hit((103.0, 14.0)), None);
        assert!(tabs.press((25.0, 14.0), 100.0));
        tabs.move_to(30.0, 120.0).unwrap();
        tabs.move_to(82.0, 200.0).unwrap();
        assert_eq!(
            tabs.release(210.0, true),
            Release::Reordered(
                [
                    "Secondary,Media,AudioMixer,Timer",
                    &SUPPORTED_NAV_TAB_KEYS[4..].join(","),
                ]
                .join(",")
            )
        );
        assert_eq!(tabs.hit((25.0, 14.0)), Some(Tab::Page(NotchView::Media)));
        assert_eq!(tabs.hit((77.0, 14.0)), Some(Tab::Page(NotchView::Timer)));
    }

    #[test]
    fn wheel_stops_at_the_ends_of_the_visible_tab_sequence() {
        let tabs = Navigation::new(&NotchSettings::default());
        let visible: Vec<_> = tabs.pages().collect();
        assert_eq!(tabs.wheel_tab(visible[0], 120), None);
        assert_eq!(tabs.wheel_tab(visible[visible.len() - 1], -120), None);
        for pair in visible.windows(2) {
            assert_eq!(tabs.wheel_tab(pair[0], -120), Some(pair[1]));
            assert_eq!(tabs.wheel_tab(pair[1], 120), Some(pair[0]));
        }
    }

    #[test]
    fn keyboard_follows_the_same_visible_slots_as_mouse_input() {
        let tabs = Navigation::new(&NotchSettings {
            nav_tab_order: "Timer,Camera,Media,AudioMixer".into(),
            visible_nav_tabs: "Timer,Camera,Media,AudioMixer".into(),
            hide_camera: true,
            ..Default::default()
        });
        assert_eq!(tabs.next_tab(NotchView::Media, true), NotchView::Timer);
        assert_eq!(tabs.next_tab(NotchView::Timer, true), NotchView::AudioMixer);
        assert_eq!(
            tabs.next_tab(NotchView::AudioMixer, false),
            NotchView::Timer
        );
        assert_eq!(tabs.next_tab(NotchView::Camera, false), NotchView::Media);
    }

    #[test]
    fn tap_hold_hysteresis_and_capture_loss_are_distinct() {
        let mut tabs = Navigation::new(&NotchSettings::default());
        tabs.press((51.0, 14.0), 0.0);
        tabs.move_to(54.0, 130.0).unwrap();
        assert_eq!(
            tabs.release(140.0, true),
            Release::Click(Tab::Page(NotchView::Secondary))
        );
        tabs.press((51.0, 14.0), 200.0);
        assert_eq!(tabs.release(280.0, false), Release::Cancel);
        tabs.press((51.0, 14.0), 300.0);
        tabs.move_to(54.0, 460.0).unwrap();
        tabs.move_to(68.0, 490.0).unwrap();
        assert_eq!(tabs.release(500.0, true), Release::Cancel);
        assert!(!tabs.pressed());
        let visual = tabs.icons(850.0);
        assert_eq!(visual[1].offset, PITCH);
        assert_eq!(visual[1].lift, 0.0);
    }

    #[test]
    fn release_preserves_position_and_settles_without_an_icon_jump() {
        let mut tabs = Navigation::new(&NotchSettings::default());
        tabs.press((129.0, 14.0), 0.0);
        tabs.move_to(122.0, 30.0).unwrap();
        tabs.move_to(50.0, 140.0).unwrap();
        let before = tabs.icons(200.0);
        assert!(matches!(tabs.release(200.0, true), Release::Reordered(_)));
        let after = tabs.icons(200.0);
        for (a, b) in before.iter().zip(after) {
            assert_eq!(a.offset, b.offset);
            assert_eq!(a.lift, b.lift);
        }
        let settled = tabs.icons(450.0);
        assert_eq!(settled[4].offset, PITCH);
        assert_eq!(settled[4].lift, 0.0);
        assert_eq!(tabs.hit((51.0, 14.0)), Some(Tab::Page(NotchView::Camera)));
    }

    #[test]
    fn tab_hover_uses_apple_out_opacity_without_press_squish() {
        let mut tabs = Navigation::new(&NotchSettings::default());
        assert!((tabs.icons(0.0)[0].opacity - 1.0).abs() < 1e-9);
        assert!((tabs.icons(0.0)[1].opacity - 0.45).abs() < 1e-9);
        assert!(tabs.hover(Some((51.0, 14.0)), 100.0, false));
        assert!(tabs.animating(175.0));
        let mid = tabs.icons(175.0)[1];
        assert!(mid.hover > 0.5 && mid.opacity > 0.75);
        assert_eq!(tabs.icons(280.0)[1].press, 0.0);
        tabs.set_active(NotchView::Secondary, 300.0, false);
        assert!(tabs.hover(None, 300.0, false));
        assert!(!tabs.animating(600.0));
        assert!((tabs.icons(600.0)[1].opacity - 1.0).abs() < 1e-9);
        assert!((tabs.icons(600.0)[0].opacity - 0.45).abs() < 1e-9);
        assert_eq!(tabs.slot_index(NotchView::Secondary), Some(1));
    }

    #[test]
    fn all_six_slots_and_dynamic_island_nav_y_offset_hit_across_full_height() {
        let mut tabs = Navigation::new(&NotchSettings::default());
        let nav_y = 5.0;
        for (slot, expected) in (0_u8..6).zip(PAGES) {
            let x = 25.0 + f64::from(slot) * PITCH;
            assert_eq!(tabs.hit((x, 6.0 - nav_y)), Some(Tab::Page(expected)));
            assert_eq!(tabs.hit((x, 31.5 - nav_y)), Some(Tab::Page(expected)));
            assert_eq!(tabs.hit((x, 5.9 - nav_y)), None);
            assert_eq!(tabs.hit((x, 32.0 - nav_y)), None);
            assert_eq!(tabs.hit((x, 31.5)), None);
            assert!(tabs.press((x, 31.5 - nav_y), 100.0));
            assert_eq!(
                tabs.release(140.0, true),
                Release::Click(Tab::Page(expected))
            );
        }
    }

    #[test]
    fn dragging_reports_true_only_after_lift_threshold_and_clears_on_release() -> crate::Result<()>
    {
        let mut tabs = Navigation::new(&NotchSettings::default());
        assert!(!tabs.dragging());
        assert!(tabs.press((25.0, 14.0), 0.0));
        assert!(!tabs.dragging());
        tabs.move_to(28.0, 40.0)?;
        assert!(!tabs.dragging());
        tabs.move_to(32.0, 50.0)?;
        assert!(tabs.dragging());
        assert_eq!(tabs.release(60.0, true), Release::Cancel);
        assert!(!tabs.dragging());
        Ok(())
    }

    #[test]
    fn pointer_jitter_during_press_preserves_hover_until_drag_lifts() -> crate::Result<()> {
        let mut tabs = Navigation::new(&NotchSettings::default());
        assert!(tabs.hover(Some((51.0, 14.0)), 0.0, true));
        assert!(tabs.press((51.0, 14.0), 10.0));
        tabs.move_to(52.0, 20.0)?;
        assert!(!tabs.dragging());
        assert!(!tabs.hover(Some((52.0, 14.0)), 20.0, true));
        assert!((tabs.icons(20.0)[1].hover - 1.0).abs() < 1e-9);
        tabs.move_to(60.0, 30.0)?;
        assert!(tabs.dragging());
        assert!(tabs.hover(Some((60.0, 14.0)), 30.0, true));
        assert!(tabs.icons(30.0)[1].hover.abs() < 1e-9);
        Ok(())
    }

    #[test]
    fn reduced_motion_snaps_nav_drag_lift_glide_and_settle() -> crate::Result<()> {
        let mut tabs = Navigation::new(&NotchSettings::default());
        tabs.reduced = true;
        assert!(tabs.press((129.0, 14.0), 0.0));
        tabs.move_to(122.0, 30.0)?;
        assert!((tabs.icons(30.0)[4].lift - 1.0).abs() < 1e-9);
        tabs.move_to(50.0, 40.0)?;
        assert!(!tabs.animating(40.0));
        assert!(matches!(tabs.release(50.0, true), Release::Reordered(_)));
        assert!(!tabs.animating(50.0));
        let settled = tabs.icons(50.0);
        assert!((settled[4].offset - PITCH).abs() < 1e-9);
        assert!(settled[4].lift.abs() < 1e-9);
        Ok(())
    }

    #[test]
    fn tools_share_the_bar_with_pages_and_only_pages_are_navigated() {
        let mut tabs = Navigation::new(&NotchSettings {
            nav_tab_order: "Screenshot,Media,Notes,Timer".into(),
            visible_nav_tabs: "Screenshot,Notes,Timer".into(),
            hide_camera: true,
            ..Default::default()
        });
        assert_eq!(
            tabs.tabs(),
            [
                Tab::Tool(1),
                Tab::Page(NotchView::Media),
                Tab::Tool(0),
                Tab::Page(NotchView::Timer)
            ]
        );
        assert_eq!(tabs.next_tab(NotchView::Media, false), NotchView::Timer);
        assert_eq!(tabs.wheel_tab(NotchView::Media, 120), None);
        assert!(tabs.press((25.0, 14.0), 0.0));
        assert_eq!(tabs.release(10.0, true), Release::Click(Tab::Tool(1)));
        assert_eq!(tabs.tab_center(Tab::Tool(0), 0.0), Some((77.0, 14.0)));
        assert_eq!(tabs.tab_center(Tab::Tool(5), 0.0), None);
    }

    fn all_icons() -> NotchSettings {
        NotchSettings {
            visible_nav_tabs: SUPPORTED_NAV_TAB_KEYS.join(","),
            ..Default::default()
        }
    }

    #[test]
    fn every_icon_can_show_and_answers_to_a_click() {
        let mut tabs = Navigation::new(&all_icons());
        assert_eq!(tabs.tabs().len(), TABS);
        assert_eq!(Navigation::new(&NotchSettings::default()).tabs().len(), 8);
        for tab in tabs.tabs() {
            let center = tabs.tab_center(tab, 0.0).unwrap();
            assert!(center.0 < tabs.length());
            assert!(tabs.press(center, 0.0));
            assert_eq!(tabs.release(10.0, true), Release::Click(tab));
        }
        assert_eq!(tabs.wheel((100.0, 14.0), -120.0, 0.0), None);
    }

    #[test]
    fn icons_that_do_not_fit_scroll_and_the_current_one_comes_into_view() {
        let mut tabs = Navigation::new(&all_icons());
        tabs.reduced = true;
        tabs.fit(300.0);
        let last = *tabs.tabs().last().unwrap();
        assert_eq!(tabs.tab_center(last, 0.0), None);
        assert_eq!(tabs.hit((310.0, 14.0)), None);
        assert_eq!(tabs.wheel((100.0, 60.0), -120.0, 0.0), None);
        assert_eq!(tabs.wheel((100.0, 14.0), 120.0, 0.0), Some(false));
        assert_eq!(tabs.wheel((100.0, 14.0), -120.0, 0.0), Some(true));
        assert_eq!(tabs.hit((25.0, 14.0)), Some(Tab::Page(PAGES[2])));
        tabs.show(last, 0.0);
        let center = tabs.tab_center(last, 0.0).unwrap();
        assert!(center.0 < 300.0);
        assert_eq!(tabs.hit(center), Some(last));
        tabs.set_active(NotchView::Media, 0.0, true);
        assert_eq!(
            tabs.tab_center(Tab::Page(NotchView::Media), 0.0),
            Some((25.0, 14.0))
        );
        tabs.fit(1000.0);
        assert!(tabs.icons(0.0).iter().all(|icon| icon.visible));
    }

    #[test]
    fn a_scrolled_icon_can_be_moved() -> crate::Result<()> {
        let mut tabs = Navigation::new(&all_icons());
        tabs.reduced = true;
        tabs.fit(300.0);
        let last = *tabs.tabs().last().unwrap();
        tabs.show(last, 0.0);
        let (x, y) = tabs.tab_center(last, 0.0).unwrap();
        assert!(tabs.press((x, y), 0.0));
        tabs.move_to(x - 6.0, 10.0)?;
        tabs.move_to(x - 6.0 - PITCH, 20.0)?;
        assert!(matches!(tabs.release(30.0, true), Release::Reordered(_)));
        assert_eq!(tabs.tabs()[TABS - 2], last);
        assert_eq!(tabs.hit((x - PITCH, y)), Some(last));
        Ok(())
    }
}

/// What an icon of the bar opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Page(NotchView),
    /// A place in `halo::shortcuts::TOOLS`.
    Tool(usize),
}

impl Tab {
    pub fn at(index: usize) -> Self {
        PAGES
            .get(index)
            .map_or(Self::Tool(index.saturating_sub(PAGES.len())), |&page| {
                Self::Page(page)
            })
    }

    /// Its name, in the language of the notch.
    pub fn name(self, locale: &vnotch_core::i18n::LocaleService) -> String {
        match self {
            Self::Page(page) => PAGES
                .iter()
                .position(|&item| item == page)
                .map_or_else(String::new, |index| locale.get(PAGE_NAMES[index])),
            Self::Tool(tool) => {
                let lang = crate::settings_editor::halo_lang(locale);
                crate::halo::shortcuts::TOOLS
                    .get(tool)
                    .map_or("", |shortcut| halo_core::i18n::t(lang, shortcut.name))
                    .to_owned()
            }
        }
    }

    pub fn index(self) -> Option<usize> {
        match self {
            Self::Page(page) => PAGES.iter().position(|&item| item == page),
            Self::Tool(tool) => Some(PAGES.len() + tool).filter(|&index| index < TABS),
        }
    }
}

/// The order of the bar, as places in `SUPPORTED_NAV_TAB_KEYS`.
fn order(settings: &NotchSettings) -> Vec<usize> {
    resolve_full_nav_tab_order(Some(&settings.nav_tab_order), None)
        .into_iter()
        .filter_map(|name| {
            SUPPORTED_NAV_TAB_KEYS
                .iter()
                .position(|key| key.eq_ignore_ascii_case(&name))
        })
        .collect()
}

/// The icons on show. The media page always is.
pub fn shown(settings: &NotchSettings) -> [bool; TABS] {
    let keys = parse_unique_tokens(&settings.visible_nav_tabs);
    SUPPORTED_NAV_TAB_KEYS.map(|key| match key {
        "Media" => true,
        "Camera" => !settings.hide_camera,
        _ => keys.iter().any(|token| token.eq_ignore_ascii_case(key)),
    })
}

#[derive(Debug, PartialEq)]
pub enum Release {
    Click(Tab),
    Reordered(String),
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Icon {
    pub offset: f64,
    pub lift: f64,
    pub hover: f64,
    pub press: f64,
    pub opacity: f64,
    pub visible: bool,
    /// A recording made with this tool is under way.
    pub recording: bool,
}

#[derive(Clone, Copy)]
struct Drag {
    start: f64,
    anchor: f64,
    initial: usize,
    target: usize,
    delta: f64,
    lifted: Option<f64>,
}

pub struct Navigation {
    pub reduced: bool,
    order: Vec<usize>,
    visible: [bool; TABS],
    /// Shown only while it stops a recording.
    lent: [bool; TABS],
    drag: Option<Drag>,
    positions: [Icon; TABS],
    from: [Icon; TABS],
    active: Option<usize>,
    hovered: Option<usize>,
    hover_fades: [ValueTween; TABS],
    opacities: [ValueTween; TABS],
    changed: f64,
    settling: bool,
    /// Room for the middles of the icons, from the first to the last one in view.
    span: f64,
    scroll: ValueTween,
}

impl Navigation {
    pub fn new(settings: &NotchSettings) -> Self {
        let mut tabs = Self {
            reduced: false,
            order: order(settings),
            visible: shown(settings),
            lent: [false; TABS],
            drag: None,
            positions: [Icon::default(); TABS],
            from: [Icon::default(); TABS],
            active: Some(0),
            hovered: None,
            hover_fades: [ValueTween::snap(0.0, Curve::AppleOut); TABS],
            opacities: std::array::from_fn(|i| {
                ValueTween::snap(if i == 0 { 1.0 } else { 0.45 }, Curve::AppleOut)
            }),
            changed: 0.0,
            settling: false,
            span: f64::INFINITY,
            scroll: ValueTween::snap(0.0, Curve::AppleOut),
        };
        tabs.positions = tabs.resting();
        tabs.from = tabs.positions;
        tabs
    }

    /// A recording that no icon on show could stop brings its own icon for as long as it lasts.
    pub fn lend(&mut self, data: &crate::halo::runtime::Snapshot) {
        use crate::halo::{runtime::Command, shortcuts::TOOLS};
        self.lent = [false; TABS];
        for (recording, command) in [
            (data.video.is_some(), Command::ToggleVideo),
            (data.audio.is_some(), Command::ToggleAudio),
        ] {
            let stops = |tool: usize| recording && TOOLS[tool].action(data) == command;
            let places = (0..TOOLS.len()).filter(|&tool| stops(tool));
            if places.clone().any(|tool| self.visible[PAGES.len() + tool]) {
                continue;
            }
            let own = places
                .into_iter()
                .find(|&tool| TOOLS[tool].command == command);
            if let Some(tool) = own {
                self.lent[PAGES.len() + tool] = true;
            }
        }
        self.positions = self.resting();
        self.from = self.positions;
    }

    fn shows(&self, index: usize) -> bool {
        self.visible[index] || self.lent[index]
    }

    fn slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.order.iter().copied().filter(|&i| self.shows(i))
    }

    fn pages(&self) -> impl Iterator<Item = NotchView> + '_ {
        self.slots().filter_map(|i| PAGES.get(i).copied())
    }

    /// Every icon on show, from left to right.
    pub fn tabs(&self) -> Vec<Tab> {
        self.slots().map(Tab::at).collect()
    }

    fn resting(&self) -> [Icon; TABS] {
        let mut icons = [Icon::default(); TABS];
        for (slot, index) in (0..).zip(self.slots()) {
            icons[index] = Icon {
                offset: f64::from(slot) * PITCH,
                visible: true,
                recording: false,
                lift: 0.0,
                hover: 0.0,
                press: 0.0,
                opacity: if self.active == Some(index) {
                    1.0
                } else {
                    0.45
                },
            };
        }
        icons
    }

    /// From the middle of the first icon to the middle of the last one.
    fn reach(&self) -> f64 {
        PITCH * super::canvas::layout_count(self.slots().count().saturating_sub(1))
    }

    /// The room the whole bar takes from the left of the notch.
    pub fn length(&self) -> f64 {
        START + self.reach() + HALF
    }

    fn overflow(&self) -> f64 {
        (self.reach() - self.span).max(0.0)
    }

    /// Gives the bar the first `length` of the notch. Icons that do not fit there scroll.
    pub fn fit(&mut self, length: f64) {
        let span = (length - START - HALF).max(PITCH);
        if (self.span - span).abs() < 0.5 {
            return;
        }
        self.span = span;
        let limit = self.overflow();
        self.scroll = ValueTween::snap(self.scroll.target().min(limit), Curve::AppleOut);
        if let Some(active) = self.active {
            self.bring(active, 0.0, true);
        }
    }

    /// Scrolls until the icon and its neighbours show.
    fn bring(&mut self, index: usize, now: f64, reduced: bool) {
        let Some(slot) = self.slots().position(|item| item == index) else {
            return;
        };
        let offset = PITCH * super::canvas::layout_count(slot);
        let (low, high) = (offset + PITCH - self.span, offset - PITCH);
        let target = self.scroll.target().max(low).min(high);
        self.scroll_to(target, now, reduced);
    }

    pub fn show(&mut self, tab: Tab, now: f64) {
        if let Some(index) = tab.index() {
            self.bring(index, now, self.reduced);
        }
    }

    fn scroll_to(&mut self, target: f64, now: f64, reduced: bool) -> bool {
        let target = target.clamp(0.0, self.overflow());
        let duration = if reduced { 0.0 } else { 220.0 };
        self.scroll.set(target, now, duration)
    }

    /// The wheel over the bar. `None` when every icon already shows or the pointer is elsewhere.
    pub fn wheel(&mut self, (x, y): (f64, f64), delta: f64, now: f64) -> Option<bool> {
        if self.overflow() <= 0.0
            || !(1.0..27.0).contains(&y)
            || !(START - HALF..START + self.span + HALF).contains(&x)
        {
            return None;
        }
        let target = (-delta / 120.0).mul_add(2.0 * PITCH, self.scroll.target());
        Some(self.scroll_to(target, now, self.reduced))
    }

    fn slot(&self, (x, y): (f64, f64)) -> Option<usize> {
        if !(1.0..27.0).contains(&y)
            || self.overflow() > 0.0 && !(START - HALF..START + self.span + HALF).contains(&x)
        {
            return None;
        }
        // Where the icons come to rest.
        let x = x + self.scroll.target();
        (0..TABS).position(|slot| {
            let center = super::canvas::layout_count(slot).mul_add(PITCH, START);
            (center - HALF..center + HALF).contains(&x)
        })
    }

    pub fn contains(&self, page: NotchView) -> bool {
        self.pages().any(|item| item == page)
    }

    pub fn slot_index(&self, page: NotchView) -> Option<usize> {
        self.slots().position(|i| PAGES.get(i) == Some(&page))
    }

    pub fn tab_center(&self, tab: Tab, now: f64) -> Option<(f64, f64)> {
        let icon = self.icons(now)[tab.index()?];
        icon.visible.then_some((START + icon.offset, 14.0))
    }

    fn sync_opacities(&mut self, now: f64, reduced: bool) -> bool {
        let duration = if reduced { 0.0 } else { 200.0 };
        let mut changed = false;
        for (index, tween) in self.opacities.iter_mut().enumerate() {
            let target = if self.active == Some(index) || self.hovered == Some(index) {
                1.0
            } else {
                0.45
            };
            changed |= tween.set(target, now, duration);
        }
        changed
    }

    pub fn set_active(&mut self, page: NotchView, now: f64, reduced: bool) {
        self.active = PAGES.iter().position(|&item| item == page);
        if let Some(active) = self.active {
            self.bring(active, now, reduced);
        }
        self.sync_opacities(now, reduced);
    }

    pub fn snap_active(&mut self, page: NotchView) {
        self.active = PAGES.iter().position(|&item| item == page);
        if let Some(active) = self.active {
            self.bring(active, 0.0, true);
        }
        for (index, tween) in self.opacities.iter_mut().enumerate() {
            let target = if self.active == Some(index) || self.hovered == Some(index) {
                1.0
            } else {
                0.45
            };
            *tween = ValueTween::snap(target, Curve::AppleOut);
        }
    }

    pub fn next_tab(&self, current: NotchView, reverse: bool) -> NotchView {
        let Some(index) = self.pages().position(|page| page == current) else {
            return NotchView::Media;
        };
        let count = self.pages().count();
        let next = if reverse {
            index + count - 1
        } else {
            index + 1
        };
        self.pages().nth(next % count).unwrap_or(NotchView::Media)
    }

    pub fn wheel_tab(&self, current: NotchView, delta: i32) -> Option<NotchView> {
        let index = self
            .pages()
            .position(|page| page == current)
            .unwrap_or_default();
        let next = index.checked_add_signed(-isize::try_from(delta.signum()).ok()?)?;
        self.pages().nth(next).filter(|&page| page != current)
    }

    pub fn hit(&self, point: (f64, f64)) -> Option<Tab> {
        self.slots().nth(self.slot(point)?).map(Tab::at)
    }

    pub fn pressed(&self) -> bool {
        self.drag.is_some()
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some_and(|drag| drag.lifted.is_some())
    }

    pub fn hover(&mut self, point: Option<(f64, f64)>, now: f64, reduced: bool) -> bool {
        let active = if self.dragging() {
            None
        } else {
            point.and_then(|p| self.slots().nth(self.slot(p)?))
        };
        self.hovered = active;
        let duration = if reduced { 0.0 } else { 200.0 };
        let mut changed = false;
        for (index, fade) in self.hover_fades.iter_mut().enumerate() {
            changed |= fade.set(f64::from(active == Some(index)), now, duration);
        }
        changed | self.sync_opacities(now, reduced)
    }

    pub fn cancel_drag(&mut self, now: f64) -> bool {
        if self.drag.is_none() {
            return false;
        }
        let icons = self.poses(now);
        self.drag = None;
        self.from = icons;
        self.positions = self.resting();
        self.changed = now;
        self.settling = !self.reduced;
        true
    }

    pub fn animating(&self, now: f64) -> bool {
        let drag_motion = !self.reduced
            && ((self.settling && now - self.changed < 220.0)
                || (!self.settling && self.dragging() && now - self.changed < 240.0)
                || self
                    .drag
                    .and_then(|d| d.lifted)
                    .is_some_and(|start| now - start < 200.0));
        drag_motion
            || self.scroll.animating(now)
            || self.hover_fades.iter().any(|fade| fade.animating(now))
            || self.opacities.iter().any(|fade| fade.animating(now))
    }

    pub fn press(&mut self, point: (f64, f64), now: f64) -> bool {
        let Some(slot) = self.slot(point) else {
            return false;
        };
        if slot >= self.slots().count() {
            return false;
        }
        self.drag = Some(Drag {
            start: now,
            anchor: point.0,
            initial: slot,
            target: slot,
            delta: 0.0,
            lifted: None,
        });
        true
    }

    pub fn move_to(&mut self, x: f64, now: f64) -> super::Result<()> {
        let Some(mut drag) = self.drag else {
            return Ok(());
        };
        let distance = (x - drag.anchor).abs();
        if drag.lifted.is_none() {
            if distance <= 4.0 && (now - drag.start < 160.0 || distance <= 2.0) {
                return Ok(());
            }
            drag.lifted = Some(now);
            drag.anchor = x;
        }
        drag.delta = x - drag.anchor;
        if self.overflow() > 0.0 {
            // A lifted icon stays among those in view.
            let rest = PITCH * super::canvas::layout_count(drag.initial);
            let low = self.scroll.target() - rest;
            drag.delta = drag.delta.clamp(low, low + self.span);
        }
        let initial = i32::try_from(drag.initial)?;
        let pitch = PITCH;
        let target = calculate_target_slot_hysteresis(
            i32::try_from(drag.target)?,
            f64::from(initial) * pitch + drag.delta,
            pitch,
            i32::try_from(self.slots().count())?,
        )?;
        if usize::try_from(target)? != drag.target {
            self.from = self.poses(now);
            self.changed = now;
            self.settling = false;
            drag.target = usize::try_from(target)?;
            let mut icons = self.resting();
            for (slot, index) in (0..).zip(self.slots()) {
                icons[index].offset += calculate_neighbor_offset(slot, initial, target, pitch)?;
            }
            self.positions = icons;
        }
        self.drag = Some(drag);
        Ok(())
    }

    /// The icons as they show: scrolled, and fading out where more of them follow.
    pub fn icons(&self, now: f64) -> [Icon; TABS] {
        let mut icons = self.poses(now);
        let overflow = self.overflow();
        if overflow <= 0.0 {
            return icons;
        }
        let scroll = self.scroll.value(now);
        // The fade starts one icon before the edge, but only when icons are left on that side.
        let fade = |outside: f64, left: f64| {
            let inside = left.clamp(0.0, PITCH);
            1.0 - ((outside + inside) / (inside + HALF)).clamp(0.0, 1.0)
        };
        for icon in icons.iter_mut().filter(|icon| icon.visible) {
            icon.offset -= scroll;
            let shown =
                fade(-icon.offset, scroll).min(fade(icon.offset - self.span, overflow - scroll));
            icon.opacity *= mix(shown, 1.0, icon.lift);
            icon.visible = icon.opacity > 0.001;
        }
        icons
    }

    fn poses(&self, now: f64) -> [Icon; TABS] {
        let ease = |t| super::motion::spline(t, (0.32, 0.72), (0.0, 1.0));
        let mut icons = self.positions;
        let duration = if self.settling { 220.0 } else { 240.0 };
        let t = ease(progress(now - self.changed, duration));
        if !self.reduced && t < 1.0 {
            for (icon, from) in icons.iter_mut().zip(self.from) {
                icon.offset = mix(from.offset, icon.offset, t);
                icon.lift = mix(from.lift, icon.lift, t);
            }
        }
        if let Some(drag) = self.drag
            && let Some(start) = drag.lifted
            && let Some(index) = self.slots().nth(drag.initial)
        {
            icons[index].offset = self.positions[index].offset + drag.delta;
            icons[index].lift = if self.reduced {
                1.0
            } else {
                ease(progress(now - start, 200.0))
            };
        }
        for (index, icon) in icons.iter_mut().enumerate() {
            icon.hover = self.hover_fades[index].value(now);
            icon.opacity = mix(self.opacities[index].value(now), 1.0, icon.lift);
            icon.press = 0.0;
        }
        icons
    }

    pub fn release(&mut self, now: f64, clicked: bool) -> Release {
        let icons = self.poses(now);
        let Some(drag) = self.drag.take() else {
            return Release::Cancel;
        };
        let Some(index) = self.slots().nth(drag.initial) else {
            return Release::Cancel;
        };
        if drag.lifted.is_none() {
            return if clicked {
                Release::Click(Tab::at(index))
            } else {
                Release::Cancel
            };
        }
        self.reorder(drag);
        self.from = icons;
        self.positions = self.resting();
        self.changed = now;
        self.settling = !self.reduced;
        if drag.target == drag.initial {
            return Release::Cancel;
        }
        Release::Reordered(
            self.order
                .iter()
                .map(|&i| SUPPORTED_NAV_TAB_KEYS[i])
                .collect::<Vec<_>>()
                .join(","),
        )
    }

    fn reorder(&mut self, drag: Drag) {
        let visible = self
            .order
            .iter()
            .enumerate()
            .filter(|(_, index)| self.shows(**index))
            .map(|(slot, _)| slot)
            .collect::<Vec<_>>();
        let item = self.order.remove(visible[drag.initial]);
        self.order.insert(visible[drag.target], item);
    }
}
