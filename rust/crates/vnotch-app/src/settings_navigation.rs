//! Sidebar motion from `SettingsWindow.Navigation.cs`, `SettingsSelectionMotion` and `SettingsNavHoverMotion`.
use super::{Canvas, Color, GROUPS, INK, Rect, Result, SECTIONS, Section};
use image::GrayImage;
use vnotch_core::foundation::math::{
    MenuNavStepInput, NavHoverSpringState, NavHoverStepInput, NavPillSpringState, NavPillVisual,
    step_nav_hover, step_nav_pill,
};
use vnotch_core::i18n::LocaleService;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_one_place_in_the_menu() {
        for (section, name) in SECTIONS {
            let places = GROUPS
                .iter()
                .flat_map(|(.., pages)| pages.iter())
                .filter(|&&page| page == section)
                .count();
            assert_eq!(places, 1, "{name}");
            let open = section.group();
            assert!(line(Row::Page(section), open).is_some(), "{name}");
            assert!(rows(open).count() <= VISIBLE, "{name}");
            assert!(TOP + offset(rows(open).count()) <= BOTTOM, "{name}");
        }
    }

    #[test]
    fn opening_a_group_closes_the_other_one() {
        let mut motion = Navigation::new(Section::Appearance);
        assert_eq!(motion.fold.amounts()[0].to_bits(), 1.0_f64.to_bits());
        motion.select(Section::Network, false);
        motion.advance(0.08, false);
        let halfway = motion.fold.amounts();
        let network = Section::Network.group();
        assert!((0.1..0.99).contains(&halfway[network]) && halfway[0] > 0.0);
        assert!(motion.moving());
        motion.advance(1.0, false);
        let done = motion.fold.amounts();
        assert_eq!(done[0].to_bits(), 0.0_f64.to_bits());
        assert_eq!(done[network].to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn gaps_keep_hover_and_reentry_keeps_momentum() {
        let mut motion = Navigation::new(Section::Appearance);
        // The first group is open: its name, then its pages.
        assert_eq!(motion.row_at((80.0, 110.0)), Some(Row::Group(0)));
        assert_eq!(motion.row_at((80.0, 139.0)), Some(Row::Page(Section::Appearance)));
        assert!(motion.hover(Some(Row::Page(Section::Skins)), false));
        motion.advance(0.1, false);
        assert_eq!(motion.row_at((80.0, 182.0)), Some(Row::Page(Section::Skins)));
        assert_eq!(
            motion.row_at((80.0, 193.0)),
            Some(Row::Page(Section::ControlCenter))
        );
        assert_eq!(motion.row_at((203.5, 193.0)), None);
        assert_eq!(motion.row_at((80.0, 560.0)), None);
        motion.hover(Some(Row::Group(3)), false);
        motion.advance(0.016, false);
        assert!(motion.hover_state.y_velocity > 0.0);
        let state = motion.hover_state;
        motion.hover(Some(Row::Page(Section::Behavior)), false);
        assert_eq!(motion.hover_state, state);
        motion.hover(None, false);
        motion.advance(0.1, false);
        motion.advance(0.1, false);
        let fading = motion.hover_state;
        assert!((0.001..0.05).contains(&fading.opacity));
        motion.hover(Some(Row::Group(5)), false);
        assert_eq!(motion.hover_state, fading);
        for _ in 0..60 {
            motion.advance(1.0 / 60.0, false);
        }
        assert!(!motion.moving());
        assert_eq!(motion.hover_state.opacity.to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn selection_retargets_both_edges_and_reduced_motion_snaps() {
        let mut motion = Navigation::new(Section::Appearance);
        motion.hover(Some(Row::Page(Section::FileTray)), false);
        motion.select(Section::FileTray, false);
        motion.advance(1.0 / 60.0, false);
        let selection = motion.pill;
        assert!(selection.bottom_velocity > selection.top_velocity);
        motion.select(Section::Behavior, false);
        assert_eq!(selection, motion.pill);
        motion.hover(Some(Row::Page(Section::Behavior)), true);
        assert!(!motion.moving());
        assert_eq!(motion.pose(), [116.5, 1.0, 1.0, 116.5, 0.0, 0.12]);
    }

    #[test]
    fn sidebar_nav_labels_fit_without_truncation_across_all_locales() -> Result<()> {
        let locale = LocaleService::new(&[]);
        for dpi in [96_u32, 120] {
            let scale = f64::from(dpi) / 96.0;
            let mut font = crate::text::Font::menu(dpi, crate::text::Weight::Bold)?;
            let mut img = image::RgbaImage::new(240, 48);
            let mut canvas = Canvas {
                target: crate::canvas::Target {
                    clip: crate::clock::Clip {
                        left: 0,
                        top: 0,
                        right: 240,
                        bottom: 48,
                    },
                    image: &mut img,
                    origin: (0.0, 0.0),
                    scale,
                    opacity: 1.0,
                },
                font: &mut font,
            };
            for lang in ["vi", "en", "ru", "fr", "it", "pl", "ja"] {
                locale.set_language(lang);
                let groups = GROUPS.iter().map(|&(key, ..)| (key, locale.get(key)));
                let pages = SECTIONS.map(|(section, key)| (key, section.title(&locale)));
                for (key, label) in groups.chain(pages) {
                    let em = nav_label_em(&mut canvas, &label, NAV_LABEL_MAX_W)?;
                    assert!(
                        (10.4..=13.0).contains(&em),
                        "unexpected sidebar font size {em} for {lang}/{key} ({label})"
                    );
                    if matches!(lang, "vi" | "en") {
                        let width = canvas.font.label(&label, em)?.advance / scale;
                        assert!(
                            width <= NAV_LABEL_MAX_W + 0.05,
                            "sidebar label truncated for {lang}/{key} ({label}): {width:.2} > {NAV_LABEL_MAX_W} at {dpi} DPI"
                        );
                        let trimmed = canvas.trimmed(&label, NAV_LABEL_MAX_W, em)?;
                        assert_eq!(
                            trimmed, label,
                            "sidebar label trimmed with ellipsis for {lang}/{key} at {dpi} DPI"
                        );
                    }
                }
            }
        }
        Ok(())
    }
}

const TOP: f64 = 95.0;
const HEIGHT: f64 = 28.0;
const STEP: f64 = 29.0;
const WIDTH: f64 = 174.0;
/// Where the menu ends, above the link to the project.
const BOTTOM: f64 = 576.0;
/// The most lines the menu can show: every group, and the pages of the largest one.
pub(super) const VISIBLE: usize = GROUPS.len() + 6;
/// Pages sit further right than the group that holds them.
const INDENT: f64 = 12.0;
const NAV_LABEL_MAX_W: f64 = 119.0;
const INACTIVE: [u8; 4] = [255, 255, 255, 115];
/// The group of the page on screen.
const OPEN: [u8; 4] = [255, 255, 255, 200];
const HOVERED: [u8; 4] = [216, 220, 228, 255];
const ACTIVE: [u8; 4] = [INK[0], INK[1], INK[2], 255];
const FADE_SECONDS: f64 = 0.12;
const FOLD_SECONDS: f64 = 0.24;

/// A line of the menu. Only the group of the page on screen shows its pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Group(usize),
    Page(Section),
}

impl Row {
    /// Its place in the arrays that hold one entry per line.
    fn index(self) -> usize {
        match self {
            Self::Group(group) => group,
            Self::Page(section) => GROUPS.len() + section as usize,
        }
    }

    /// The page a click opens: a group opens on its first one.
    pub(super) fn page(self) -> Section {
        match self {
            Self::Group(group) => GROUPS[group].2[0],
            Self::Page(section) => section,
        }
    }
}

const ROWS: usize = GROUPS.len() + SECTIONS.len();

/// The lines shown while `open` is the open group, from top to bottom.
pub(super) fn rows(open: usize) -> impl Iterator<Item = Row> {
    GROUPS
        .iter()
        .enumerate()
        .flat_map(move |(group, (.., pages))| {
            let pages = if group == open { *pages } else { &[] };
            std::iter::once(Row::Group(group)).chain(pages.iter().copied().map(Row::Page))
        })
}

fn line(row: Row, open: usize) -> Option<usize> {
    rows(open).position(|shown| shown == row)
}

pub(super) fn slot(line: usize) -> Rect {
    [29.0, TOP + offset(line), WIDTH, HEIGHT]
}

fn offset(line: usize) -> f64 {
    0.5 + STEP * crate::canvas::layout_count(line)
}

/// A page's place in the whole menu, to know which way a page turns.
pub(super) fn order(section: Section) -> (usize, usize) {
    let group = section.group();
    let place = GROUPS[group].2.iter().position(|&page| page == section);
    (group, place.unwrap_or_default())
}

/// Where the selected page rests once its group is open.
fn resting(section: Section) -> f64 {
    offset(line(Row::Page(section), section.group()).unwrap_or_default())
}

#[derive(Clone, Copy)]
struct Ink {
    from: [u8; 4],
    target: [u8; 4],
    elapsed: f64,
}

impl Ink {
    fn solid(target: [u8; 4]) -> Self {
        Self {
            from: target,
            target,
            elapsed: FADE_SECONDS,
        }
    }

    fn current(self) -> [u8; 4] {
        if self.elapsed >= FADE_SECONDS {
            return self.target;
        }
        let remaining = (1.0 - self.elapsed / FADE_SECONDS).powi(3);
        std::array::from_fn(|index| {
            let end = f64::from(self.target[index]);
            super::byte(end + (f64::from(self.from[index]) - end) * remaining)
        })
    }

    fn retarget(&mut self, target: [u8; 4]) {
        if target == ACTIVE {
            *self = Self::solid(target);
        } else if self.target != target {
            *self = Self {
                from: self.current(),
                target,
                elapsed: 0.0,
            };
        }
    }
}

/// How far open each group is, from 0 to 1.
#[derive(Clone, Copy)]
struct Fold {
    from: [f64; GROUPS.len()],
    open: usize,
    elapsed: f64,
}

impl Fold {
    fn settled(open: usize) -> Self {
        Self {
            from: [0.0; GROUPS.len()],
            open,
            elapsed: FOLD_SECONDS,
        }
    }

    fn moving(&self) -> bool {
        self.elapsed < FOLD_SECONDS
    }

    fn amounts(&self) -> [f64; GROUPS.len()] {
        let remaining = (1.0 - (self.elapsed / FOLD_SECONDS).min(1.0)).powi(3);
        std::array::from_fn(|group| {
            let end = if group == self.open { 1.0 } else { 0.0 };
            end + (self.from[group] - end) * remaining
        })
    }

    fn select(&mut self, open: usize) {
        if self.open != open {
            *self = Self {
                from: self.amounts(),
                open,
                elapsed: 0.0,
            };
        }
    }
}

pub struct Navigation {
    pub selected: Section,
    hovered: Option<Row>,
    pill: NavPillSpringState,
    visual: NavPillVisual,
    hover_state: NavHoverSpringState,
    hover_y: f64,
    ink: [Ink; ROWS],
    fold: Fold,
    selecting: bool,
    hovering: bool,
}

impl Navigation {
    pub fn new(selected: Section) -> Self {
        let y = resting(selected);
        let mut ink = [Ink::solid(INACTIVE); ROWS];
        ink[Row::Page(selected).index()] = Ink::solid(ACTIVE);
        ink[selected.group()] = Ink::solid(OPEN);
        Self {
            selected,
            hovered: None,
            pill: NavPillSpringState {
                top: y,
                bottom: y + HEIGHT,
                top_velocity: 0.0,
                bottom_velocity: 0.0,
                width_scale: 1.0,
                width_velocity: 0.0,
            },
            visual: NavPillVisual {
                translate_y: y,
                scale_x: 1.0,
                scale_y: 1.0,
            },
            hover_state: NavHoverSpringState {
                y: 0.0,
                y_velocity: 0.0,
                opacity: 0.0,
                opacity_velocity: 0.0,
                selected_opacity: 0.0,
                selected_velocity: 0.0,
            },
            hover_y: 0.0,
            ink,
            fold: Fold::settled(selected.group()),
            selecting: false,
            hovering: false,
        }
    }

    pub fn moving(&self) -> bool {
        self.selecting
            || self.hovering
            || self.fold.moving()
            || self.ink.iter().any(|color| color.elapsed < FADE_SECONDS)
    }

    pub fn hovered(&self) -> Option<Row> {
        self.hovered
    }

    pub fn row_at(&self, point: (f64, f64)) -> Option<Row> {
        if !super::contains([29.0, TOP, WIDTH, BOTTOM - TOP], point) {
            return None;
        }
        let open = self.selected.group();
        if point.1 >= TOP + offset(rows(open).count()) {
            return None;
        }
        // WPF leaves the previous hover intact in the 1 DIP row margin.
        rows(open)
            .enumerate()
            .find_map(|(line, row)| super::contains(slot(line), point).then_some(row))
            .or(self.hovered)
    }

    pub fn hover(&mut self, hovered: Option<Row>, reduced: bool) -> bool {
        if self.hovered == hovered {
            return false;
        }
        if let Some(line) = hovered.and_then(|row| line(row, self.selected.group())) {
            self.hover_y = offset(line);
            // Re-entering during a fade retains both velocity and position.
            if !self.hovering
                && self.hover_state.opacity == 0.0
                && (hovered != Some(Row::Page(self.selected)) || self.hovered.is_none())
            {
                self.hover_state.y = self.hover_y;
                self.hover_state.y_velocity = 0.0;
            }
        }
        self.hovered = hovered;
        self.retarget(reduced);
        true
    }

    pub fn select(&mut self, selected: Section, reduced: bool) {
        if self.selected != selected {
            self.selected = selected;
            self.selecting = true;
            let open = selected.group();
            if self.fold.open != open {
                self.fold.select(open);
                // The lines moved under the pointer; the next move finds the new one.
                self.hovered = None;
            }
            self.retarget(reduced);
        }
    }

    fn retarget(&mut self, reduced: bool) {
        let open = self.selected.group();
        let pages = SECTIONS.iter().map(|&(section, _)| Row::Page(section));
        for row in (0..GROUPS.len()).map(Row::Group).chain(pages) {
            let target = if row == Row::Page(self.selected) {
                ACTIVE
            } else if Some(row) == self.hovered {
                HOVERED
            } else if row == Row::Group(open) {
                OPEN
            } else {
                INACTIVE
            };
            self.ink[row.index()].retarget(target);
        }
        self.hovering = true;
        if reduced {
            self.advance(0.0, true);
        }
    }

    pub fn advance(&mut self, elapsed_seconds: f64, reduced_motion: bool) {
        self.fold.elapsed = if reduced_motion {
            FOLD_SECONDS
        } else {
            (self.fold.elapsed + elapsed_seconds).min(FOLD_SECONDS)
        };
        if self.selecting {
            let (visual, settled) = step_nav_pill(
                &mut self.pill,
                MenuNavStepInput {
                    target_y: resting(self.selected),
                    item_height: HEIGHT,
                    elapsed_seconds,
                    reduced_motion,
                },
            );
            self.visual = visual;
            self.selecting = !settled;
        }
        if self.hovering {
            let selected = self.hovered == Some(Row::Page(self.selected));
            self.hovering = !step_nav_hover(
                &mut self.hover_state,
                NavHoverStepInput {
                    target_y: self.hover_y,
                    visible: self.hovered.is_some() && !selected,
                    selected,
                    elapsed_seconds,
                    reduced_motion,
                },
            );
        }
        for color in &mut self.ink {
            color.elapsed = if reduced_motion {
                FADE_SECONDS
            } else {
                (color.elapsed + elapsed_seconds).min(FADE_SECONDS)
            };
        }
    }

    pub fn pose(&self) -> [f64; 6] {
        [
            self.visual.translate_y,
            self.visual.scale_x,
            self.visual.scale_y,
            self.hover_state.y,
            self.hover_state.opacity.clamp(0.0, 1.0),
            self.hover_state.selected_opacity.clamp(0.0, 1.0) * 0.12,
        ]
    }

    fn draw_indicators(&self, canvas: &mut Canvas<'_>, accent: Color) {
        let [y, sx, sy, hover_y, alpha, overlay] = self.pose();
        canvas.target.opacity = alpha * 24.0 / 255.0;
        canvas.fill([29.0, TOP + hover_y, WIDTH, HEIGHT], 14.0, accent);
        let active = [
            116.0 - WIDTH * sx / 2.0,
            TOP + y + HEIGHT * (1.0 - sy) / 2.0,
            WIDTH * sx,
            HEIGHT * sy,
        ];
        canvas.target.opacity = 1.0;
        let tint = crate::canvas::tint(accent, [228, 230, 235], overlay);
        canvas.fill(active, 14.0 * sy.min(sx), tint);
    }

    pub(super) fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        (icons, locale): (&GrayImage, &LocaleService),
        (accent, searching, entrance, feedback): (
            Color,
            bool,
            Option<&super::entrance::Entrance>,
            &super::feedback::Feedback,
        ),
    ) -> Result<()> {
        if !searching {
            self.draw_indicators(canvas, accent);
        }
        let glyphs = crate::halo::shortcuts::icons()?;
        let dim = if searching { 0.35 } else { 1.0 };
        let mut top = TOP + 0.5;
        let mut shown = 0;
        for (group, (&(key, cell, pages), amount)) in
            GROUPS.iter().zip(self.fold.amounts()).enumerate()
        {
            let (fade, slide) = entrance.map_or((1.0, 0.0), |motion| motion.row(shown));
            shown += 1;
            let center = top + HEIGHT / 2.0 + slide;
            let [r, g, b, opacity] = self.ink(Row::Group(group), searching);
            canvas.target.opacity = fade * f64::from(opacity) / 255.0 * dim;
            canvas.icon((glyphs, cell), (48.0, center), (0.9, 0.0, [r, g, b]));
            draw_nav_label(
                canvas,
                &locale.get(key),
                (65.0, center, NAV_LABEL_MAX_W),
                [r, g, b],
            )?;
            draw_chevron(canvas, (192.0, center), amount, [r, g, b]);
            for (place, &section) in pages.iter().enumerate() {
                if amount <= 0.0 {
                    break;
                }
                let (fade, slide) = entrance.map_or((1.0, 0.0), |motion| motion.row(shown));
                shown += 1;
                let below = STEP * crate::canvas::layout_count(place + 1) * amount;
                let center = top + below + HEIGHT / 2.0 + slide;
                let [r, g, b, opacity] = self.ink(Row::Page(section), searching);
                let badge = feedback.badge_pose(SECTIONS[section as usize].1);
                let show_badge = badge.is_some_and(|(alpha, _)| alpha > 0.0);
                let room = if show_badge { 74.0 } else { NAV_LABEL_MAX_W };
                // Lines fade in once they have left the one above them.
                let reveal = amount * amount;
                canvas.target.opacity = fade * reveal * f64::from(opacity) / 255.0 * dim;
                let (atlas, cell, size) = section
                    .tool_icon()
                    .map_or((icons, section as u32, 1.0), |cell| (glyphs, cell, 0.9));
                let icon_x = 48.0 + INDENT;
                canvas.icon((atlas, cell), (icon_x, center), (size, 0.0, [r, g, b]));
                draw_nav_label(
                    canvas,
                    &section.title(locale),
                    (65.0 + INDENT, center, room),
                    [r, g, b],
                )?;
                if show_badge && let Some((alpha, scale)) = badge {
                    let pose = (fade * reveal * alpha, scale);
                    draw_new_badge(canvas, locale, (197.0, center), pose)?;
                }
            }
            top += STEP * (1.0 + crate::canvas::layout_count(pages.len()) * amount);
        }
        canvas.target.opacity = 1.0;
        Ok(())
    }

    fn ink(&self, row: Row, searching: bool) -> [u8; 4] {
        if searching {
            INACTIVE
        } else {
            self.ink[row.index()].current()
        }
    }
}

/// Points right while its group is closed, and down once it is open.
fn draw_chevron(canvas: &mut Canvas<'_>, (x, y): (f64, f64), open: f64, color: Color) {
    let (sin, cos) = (std::f64::consts::FRAC_PI_2 * open).sin_cos();
    let points = [(-1.6, -3.4), (1.8, 0.0), (-1.6, 3.4)]
        .map(|(px, py)| [x + px * cos - py * sin, y + px * sin + py * cos]);
    canvas.stroke_polyline(&points, 1.5, color);
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "DirectWrite accepts f32 font sizes; sidebar labels stay in 10.4..=13.0 DIPs"
)]
fn nav_label_em(canvas: &mut Canvas<'_>, text: &str, max_w: f64) -> Result<f32> {
    let base_em = 13.0_f32;
    let adv = canvas.font.label(text, base_em)?.advance / canvas.target.scale;
    if adv > max_w {
        Ok((13.0 * ((max_w - 0.5) / adv).clamp(0.80, 1.0)) as f32)
    } else {
        Ok(base_em)
    }
}

fn draw_nav_label(
    canvas: &mut Canvas<'_>,
    text: &str,
    (x, y, max_w): (f64, f64, f64),
    color: Color,
) -> Result<()> {
    let em = nav_label_em(canvas, text, max_w)?;
    canvas.menu_text(text, (x, y, max_w), (em, color))
}

pub(super) fn draw_new_badge(
    canvas: &mut Canvas<'_>,
    locale: &LocaleService,
    (right, center_y): (f64, f64),
    (opacity, scale): (f64, f64),
) -> Result<()> {
    let text = locale.get("common.new");
    let tw = canvas.font.label(&text, 9.0)?.advance / canvas.target.scale;
    let w = (tw + 10.0) * scale;
    let h = 15.0 * scale;
    let x = right - w;
    let y = center_y - h * 0.5;
    let prev = canvas.target.opacity;
    canvas.target.opacity = opacity;
    canvas.fill([x, y, w, h], 4.0 * scale, [157, 218, 184]);
    canvas.label(&text, (x + w * 0.5, center_y), (9.0, [21, 48, 34]))?;
    canvas.target.opacity = prev;
    Ok(())
}
