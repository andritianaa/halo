//! The playlists page of the notch: a click starts a playlist, next to what plays now.
use super::{
    page::icons,
    runtime::{Command, Core},
    tools::Section,
};
use crate::{
    Result,
    canvas::{Canvas, Color, Rect, Target, WHITE, layout_count, pixel_bound, rounded_sdf},
    text::Font,
};
use halo_core::i18n::{self, Lang};
use halo_modules::music::{MusicHandle, Playlist, Repeat};
use image::{GrayImage, RgbaImage};
use std::sync::Arc;

pub const WIDTH: f64 = 518.0;
const TOP: f64 = 48.0;
const HEIGHT: f64 = 260.0;
const LISTS: Rect = [20.0, TOP, 262.0, HEIGHT];
const PLAYER: Rect = [292.0, TOP, 206.0, HEIGHT];
/// The side of the picture of a track, in pixels: sharp on a screen at 300 %.
const COVER: u32 = 168;
const ROWS: usize = 6;
const ROW: f64 = 34.0;
const FIRST_ROW: f64 = TOP + 44.0;
const CARD: Color = [22; 3];
const RAISED: Color = [38; 3];
const HOVER: Color = [62; 3];
const MUTED: Color = [140; 3];

/// Cells of `icons.png`, in the order of `icons.txt`.
pub mod icon {
    pub const PLAY: u32 = 16;
    pub const PAUSE: u32 = 17;
    pub const PLUS: u32 = 19;
    pub const CHECK: u32 = 20;
    pub const CROSS: u32 = 21;
    pub const TRASH: u32 = 23;
    pub const FOLDER: u32 = 32;
    pub const STOP: u32 = 37;
    pub const DOWN: u32 = 40;
    pub const RIGHT: u32 = 41;
    pub const ARROW_DOWN: u32 = 42;
    pub const ARROW_UP: u32 = 43;
    pub const REFRESH: u32 = 45;
    pub const MUSIC: u32 = 51;
    pub const PREVIOUS: u32 = 61;
    pub const NEXT: u32 = 62;
    pub const SHUFFLE: u32 = 63;
    pub const REPEAT: u32 = 64;
    pub const REPEAT_ONE: u32 = 65;
    pub const PENCIL: u32 = 66;
    pub const BACK: u32 = 67;
}

/// What the page shows of the player and its playlists.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Music {
    pub lists: Arc<Vec<Playlist>>,
    /// The playlist that plays.
    pub list: Option<i64>,
    /// Title and artist of the current track.
    pub track: Option<(String, String)>,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub no_sound: bool,
    /// The picture in the file of the track, cut to a small square.
    pub cover: Option<Arc<RgbaImage>>,
}

/// The picture of the current track, read only once.
#[derive(Default)]
pub struct Cover {
    file: Option<Arc<Vec<u8>>>,
    image: Option<Arc<RgbaImage>>,
}

impl Cover {
    fn read(&mut self, file: Option<Arc<Vec<u8>>>) -> Option<Arc<RgbaImage>> {
        let same = match (&self.file, &file) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.image = file
                .as_ref()
                .and_then(|bytes| image::load_from_memory(bytes).ok())
                .map(|image| Arc::new(square(&image.into_rgba8(), COVER)));
            self.file = file;
        }
        self.image.clone()
    }
}

/// The middle of a picture, `side` pixels wide and high.
fn square(image: &RgbaImage, side: u32) -> RgbaImage {
    let (width, height) = image.dimensions();
    let cut = width.min(height).max(1);
    let middle = image::imageops::crop_imm(
        image,
        (width - cut.min(width)) / 2,
        (height - cut.min(height)) / 2,
        cut,
        cut,
    );
    image::imageops::thumbnail(&*middle, side, side)
}

impl Music {
    pub fn read(music: &MusicHandle, cover: &mut Cover) -> Self {
        let now = music.playing();
        Self {
            lists: music.playlists(),
            list: now.list,
            track: now.track.map(|track| (track.title, track.artist)),
            playing: now.playing,
            shuffle: now.shuffle,
            repeat: now.repeat,
            no_sound: now.no_sound,
            cover: cover.read(now.cover),
        }
    }
}

/// What can be clicked on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Starts a playlist, or pauses it.
    List(i64),
    PlayPause,
    Stop,
    Next,
    Previous,
    Shuffle,
    Repeat,
}

pub fn press(core: &mut Core, what: Press) {
    let music = core.modules.music.clone();
    match what {
        Press::List(id) if music.playing().list == Some(id) => music.toggle(),
        Press::List(id) => music.play_playlist(id),
        Press::PlayPause => music.toggle(),
        Press::Stop => music.stop(),
        Press::Next => music.next(),
        Press::Previous => music.previous(),
        Press::Shuffle => {
            let on = !core.config.settings.music_shuffle;
            core.update(|config| config.settings.music_shuffle = on);
            music.set_shuffle(on);
        }
        Press::Repeat => {
            let repeat = Repeat::parse(&core.config.settings.music_repeat).next();
            core.update(|config| config.settings.music_repeat = repeat.name().into());
            music.set_repeat(repeat);
        }
    }
}

pub fn count(lang: Lang, tracks: usize) -> String {
    if tracks == 1 {
        i18n::t(lang, "playlists.one").to_owned()
    } else {
        i18n::tf(lang, "playlists.count", &[("n", &tracks.to_string())])
    }
}

/// A control of the page. The arrows only move the list, so they stay in the notch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Run(Command),
    Turn(bool),
}

const EDIT: Command = Command::Tools(Some(Section::Playlists));

#[derive(Default)]
pub struct Page {
    /// The first playlist on show.
    first: usize,
    hover: Option<Control>,
}

impl Page {
    fn first(&self, music: &Music) -> usize {
        self.first.min(music.lists.len().saturating_sub(ROWS))
    }

    /// Moves the list by a page. Returns `false` at its end.
    pub fn turn(&mut self, down: bool, music: &Music) -> bool {
        self.step((down, ROWS), music)
    }

    /// Moves it by some rows, as the wheel does.
    pub fn step(&mut self, (down, rows): (bool, usize), music: &Music) -> bool {
        let first = self.first(music);
        let last = music.lists.len().saturating_sub(ROWS);
        self.first = if down {
            (first + rows).min(last)
        } else {
            first.saturating_sub(rows)
        };
        self.first != first
    }

    /// The wheel belongs to a list too long to be shown, while the pointer is over it.
    pub fn scrolls(&self, music: &Music, (x, y): (f64, f64)) -> bool {
        let [left, top, width, height] = LISTS;
        music.lists.len() > ROWS
            && (left..left + width).contains(&x)
            && (top..top + height).contains(&y)
    }

    /// Every control, in reading order.
    pub fn controls(&self, music: &Music) -> Vec<(Rect, Control)> {
        let run = |press| Control::Run(Command::Music(press));
        let mut controls = Vec::new();
        let [x, y, width, height] = LISTS;
        if music.lists.is_empty() {
            let button = [x + 20.0, y + height / 2.0 + 14.0, width - 40.0, 34.0];
            return vec![(button, Control::Run(EDIT))];
        }
        if music.lists.len() > ROWS {
            for (place, down) in [(62.0, false), (34.0, true)] {
                let arrow = [x + width - place, y + 9.0, 26.0, 26.0];
                controls.push((arrow, Control::Turn(down)));
            }
        }
        let shown = music.lists.iter().skip(self.first(music)).take(ROWS);
        for (row, list) in shown.enumerate() {
            let y = FIRST_ROW + ROW * layout_count(row);
            controls.push((
                [x + 8.0, y, width - 16.0, ROW - 2.0],
                run(Press::List(list.id)),
            ));
        }
        let [x, y, width, height] = PLAYER;
        let middle = x + width / 2.0;
        if music.track.is_some() {
            for (dx, press) in [
                (-66.0, Press::Previous),
                (-22.0, Press::PlayPause),
                (22.0, Press::Stop),
                (66.0, Press::Next),
            ] {
                let button = [middle + dx - 18.0, y + 132.0, 36.0, 36.0];
                controls.push((button, run(press)));
            }
        }
        for (dx, press) in [(-24.0, Press::Shuffle), (24.0, Press::Repeat)] {
            let button = [middle + dx - 15.0, y + 178.0, 30.0, 30.0];
            controls.push((button, run(press)));
        }
        let edit = [x + 10.0, y + height - 42.0, width - 20.0, 32.0];
        controls.push((edit, Control::Run(EDIT)));
        controls
    }

    pub fn hit(&self, music: &Music, (x, y): (f64, f64)) -> Option<Control> {
        self.controls(music)
            .into_iter()
            .find(|([left, top, width, height], _)| {
                (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
            })
            .map(|(_, control)| control)
    }

    pub fn set_hover(&mut self, music: &Music, point: Option<(f64, f64)>) -> bool {
        let hover = point.and_then(|point| self.hit(music, point));
        std::mem::replace(&mut self.hover, hover) != hover
    }
}

pub struct PageView {
    font: Font,
}

impl PageView {
    pub fn new(dpi: u32) -> Result<Self> {
        Ok(Self {
            font: Font::new(dpi)?,
        })
    }

    pub fn draw(
        &mut self,
        target: Target<'_>,
        page: &Page,
        (music, lang, cover): (&Music, Lang, Option<&RgbaImage>),
    ) -> Result<()> {
        let mut panel = Panel {
            canvas: Canvas {
                target,
                font: &mut self.font,
            },
            icons: icons()?,
            page,
            music,
            lang,
            cover,
        };
        for card in [LISTS, PLAYER] {
            panel.canvas.fill(card, 18.0, CARD);
        }
        panel.player()?;
        panel.lists()
    }
}

struct Panel<'a> {
    canvas: Canvas<'a>,
    icons: &'a GrayImage,
    page: &'a Page,
    music: &'a Music,
    lang: Lang,
    cover: Option<&'a RgbaImage>,
}

impl Panel<'_> {
    fn text(&self, key: &str) -> &'static str {
        i18n::t(self.lang, key)
    }

    fn icon(&mut self, cell: u32, center: (f64, f64), (size, ink): (f64, Color)) {
        self.canvas
            .icon((self.icons, cell), center, (size, 0.0, ink));
    }

    /// A round button. One without a face of its own only shows it under the pointer.
    fn round(&mut self, (rect, control): (Rect, Control), (cell, ink): (u32, Color), face: bool) {
        let hovered = self.page.hover == Some(control);
        if hovered || face {
            let fill = if hovered { HOVER } else { RAISED };
            self.canvas.fill(rect, rect[3] / 2.0, fill);
        }
        let center = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        self.icon(cell, center, (0.9, ink));
    }

    fn lists(&mut self) -> Result<()> {
        let [x, y, width, height] = LISTS;
        if self.music.lists.is_empty() {
            let none = self.text("playlists.none");
            let middle = (x + width / 2.0, y + height / 2.0);
            self.icon(icon::MUSIC, (middle.0, middle.1 - 44.0), (1.6, MUTED));
            self.canvas
                .label(none, (middle.0, middle.1 - 8.0), (13.0, WHITE))?;
            let name = self.text("playlists.first");
            return self.wide_button(name);
        }
        let title = self.text("music.playlists");
        self.canvas
            .left(title, (x + 16.0, y + 22.0, width - 90.0), (12.0, MUTED))?;
        let first = self.page.first(self.music);
        for (rect, control) in self.page.controls(self.music) {
            match control {
                Control::Turn(down) => {
                    let more = if down {
                        first + ROWS < self.music.lists.len()
                    } else {
                        first > 0
                    };
                    let ink = if more { WHITE } else { [70; 3] };
                    self.arrow(rect, down, ink);
                }
                Control::Run(Command::Music(Press::List(id))) => self.row(rect, id)?,
                Control::Run(_) => {}
            }
        }
        Ok(())
    }

    fn arrow(&mut self, [x, y, width, height]: Rect, down: bool, ink: Color) {
        if self.page.hover == Some(Control::Turn(down)) {
            self.canvas
                .fill([x, y, width, height], height / 2.0, RAISED);
        }
        let (center, angle) = (
            (x + width / 2.0, y + height / 2.0),
            if down { 0.0 } else { std::f64::consts::PI },
        );
        self.canvas
            .icon((self.icons, icon::DOWN), center, (0.8, angle, ink));
    }

    fn row(&mut self, rect: Rect, id: i64) -> Result<()> {
        let Some(list) = self.music.lists.iter().find(|list| list.id == id) else {
            return Ok(());
        };
        let current = self.music.list == Some(id);
        let hovered = self.page.hover == Some(Control::Run(Command::Music(Press::List(id))));
        if hovered || current {
            self.canvas
                .fill(rect, 10.0, if hovered { RAISED } else { [31; 3] });
        }
        let middle = rect[1] + rect[3] / 2.0;
        let cell = match (current && self.music.playing, hovered || current) {
            (true, _) => icon::PAUSE,
            (_, true) => icon::PLAY,
            _ => icon::MUSIC,
        };
        let ink = if hovered || current { WHITE } else { MUTED };
        self.icon(cell, (rect[0] + 18.0, middle), (0.85, ink));
        let number = list.count.to_string();
        let room = self.canvas.font.label(&number, 12.0)?.advance / self.canvas.target.scale;
        let end = rect[0] + rect[2] - 10.0 - room;
        self.canvas
            .left(&number, (end, middle, room + 1.0), (12.0, MUTED))?;
        let start = rect[0] + 36.0;
        self.canvas.left(
            &list.name,
            (start, middle, end - start - 10.0),
            (13.0, WHITE),
        )
    }

    /// The button that opens the page of Settings, last on either card.
    fn wide_button(&mut self, name: &str) -> Result<()> {
        let controls = self.page.controls(self.music);
        let Some((rect, _)) = controls
            .iter()
            .find(|(_, control)| *control == Control::Run(EDIT))
        else {
            return Ok(());
        };
        let hovered = self.page.hover == Some(Control::Run(EDIT));
        self.canvas
            .fill(*rect, rect[3] / 2.0, if hovered { HOVER } else { RAISED });
        let name = self.canvas.trimmed(name, rect[2] - 24.0, 12.5)?;
        let center = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        self.canvas.label(&name, center, (12.5, WHITE))
    }

    /// Up to `lines` lines of centered text.
    fn centered(
        &mut self,
        text: &str,
        (y, lines): (f64, usize),
        style: (f32, Color),
    ) -> Result<()> {
        let width = PLAYER[2] - 28.0;
        let wrapped =
            self.canvas
                .font
                .wrap_lines(text, width * self.canvas.target.scale, style.0)?;
        for (row, line) in wrapped.iter().take(lines).enumerate() {
            let line = self.canvas.trimmed(line, width, style.0)?;
            let y = y + 17.0 * layout_count(row);
            self.canvas
                .label(&line, (PLAYER[0] + PLAYER[2] / 2.0, y), style)?;
        }
        Ok(())
    }

    /// A picture with round corners, over a card of the same shape.
    fn picture(&mut self, image: &RgbaImage, (rect, radius): (Rect, f64)) {
        let target = &mut self.canvas.target;
        let scale = target.scale;
        let left = (target.origin.0 + rect[0]) * scale;
        let top = (target.origin.1 + rect[1]) * scale;
        let side = rect[2] * scale;
        let edges = [left, top, left + side, top + side];
        let (x0, y0) = (pixel_bound(left.floor()), pixel_bound(top.floor()));
        let (x1, y1) = (
            pixel_bound((left + side).ceil()),
            pixel_bound((top + side).ceil()),
        );
        let image = square(image, pixel_bound(side.round()).max(1));
        let last = image.width() - 1;
        for y in y0..y1 {
            for x in x0..x1 {
                let point = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let inside = 0.5 - rounded_sdf(point, edges, radius * scale);
                if inside > 0.0 {
                    let [r, g, b, a] = image
                        .get_pixel(
                            pixel_bound(point.0 - left).min(last),
                            pixel_bound(point.1 - top).min(last),
                        )
                        .0;
                    let coverage = inside.min(1.0) * f64::from(a) / 255.0;
                    target.blend((x, y), [r, g, b], coverage);
                }
            }
        }
    }

    fn player(&mut self) -> Result<()> {
        if self.music.lists.is_empty() {
            let hint = self.text("playlists.intro");
            return self.centered(hint, (TOP + 113.0, 7), (12.5, MUTED));
        }
        let middle = PLAYER[0] + PLAYER[2] / 2.0;
        let tile = [middle - 28.0, TOP + 18.0, 56.0, 56.0];
        self.canvas.fill(tile, 14.0, RAISED);
        let ink = if self.music.playing { WHITE } else { MUTED };
        match self.cover.filter(|_| self.music.track.is_some()) {
            Some(cover) => self.picture(cover, (tile, 14.0)),
            None => self.icon(icon::MUSIC, (middle, TOP + 46.0), (1.5, ink)),
        }
        match &self.music.track {
            Some((title, artist)) => {
                let width = PLAYER[2] - 28.0;
                let title = self.canvas.trimmed(title, width, 14.0)?;
                self.canvas
                    .label(&title, (middle, TOP + 93.0), (14.0, WHITE))?;
                let artist = self.canvas.trimmed(artist, width, 12.0)?;
                self.canvas
                    .label(&artist, (middle, TOP + 112.0), (12.0, MUTED))?;
            }
            None => {
                let hint = if self.music.no_sound {
                    self.text("playlists.no_sound")
                } else {
                    self.text("playlists.start")
                };
                self.centered(hint, (TOP + 100.0, 4), (12.5, MUTED))?;
            }
        }
        for (rect, control) in self.page.controls(self.music) {
            let Control::Run(Command::Music(press)) = control else {
                continue;
            };
            let on = |on: bool| if on { WHITE } else { [100; 3] };
            let (cell, ink, face) = match press {
                Press::List(_) => continue,
                Press::Previous => (icon::PREVIOUS, WHITE, false),
                Press::Next => (icon::NEXT, WHITE, false),
                Press::Stop => (icon::STOP, WHITE, false),
                Press::PlayPause if self.music.playing => (icon::PAUSE, WHITE, true),
                Press::PlayPause => (icon::PLAY, WHITE, true),
                Press::Shuffle => (icon::SHUFFLE, on(self.music.shuffle), self.music.shuffle),
                Press::Repeat => {
                    let repeats = self.music.repeat != Repeat::Off;
                    let cell = if self.music.repeat == Repeat::One {
                        icon::REPEAT_ONE
                    } else {
                        icon::REPEAT
                    };
                    (cell, on(repeats), repeats)
                }
            };
            self.round((rect, control), (cell, ink), face);
        }
        let name = self.text("playlists.edit");
        self.wide_button(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn sample(lists: i64) -> Music {
        let lists = (1..=lists)
            .map(|id| Playlist {
                id,
                name: format!("List {id}"),
                count: 3,
            })
            .collect();
        Music {
            lists: Arc::new(lists),
            track: Some(("Title".into(), "Artist".into())),
            ..Music::default()
        }
    }

    #[test]
    fn controls_stay_inside_their_cards_and_never_overlap() {
        for lists in [0, 1, 6, 20] {
            let controls = Page::default().controls(&sample(lists));
            for (index, ([x, y, w, h], control)) in controls.iter().enumerate() {
                let inside = [LISTS, PLAYER].iter().any(|card| {
                    *x >= card[0]
                        && *y >= card[1]
                        && x + w <= card[0] + card[2]
                        && y + h <= card[1] + card[3]
                });
                assert!(inside, "{control:?} leaves its card");
                for ([ox, oy, ow, oh], other) in &controls[index + 1..] {
                    let apart = x + w <= *ox || ox + ow <= *x || y + h <= *oy || oy + oh <= *y;
                    assert!(apart, "{control:?} overlaps {other:?}");
                }
            }
        }
    }

    #[test]
    fn every_playlist_can_be_reached_and_a_deleted_one_leaves_no_gap() {
        let mut page = Page::default();
        let shown = |page: &Page, music: &Music| {
            let first = (LISTS[0] + 60.0, FIRST_ROW + 5.0);
            page.hit(music, first)
        };
        let list = |id| Some(Control::Run(Command::Music(Press::List(id))));
        let many = sample(8);
        assert_eq!(shown(&page, &many), list(1));
        assert!(page.turn(true, &many) && !page.turn(true, &many));
        assert_eq!(shown(&page, &many), list(3));
        assert_eq!(shown(&page, &sample(2)), list(1));
        assert!(page.turn(false, &many) && !page.turn(false, &many));
    }

    #[test]
    fn icon_numbers_match_the_atlas_list() {
        let names: Vec<_> = include_str!("icons.txt").split_whitespace().collect();
        for (cell, name) in [
            (icon::PLAY, "play"),
            (icon::PAUSE, "pause"),
            (icon::PLUS, "plus"),
            (icon::CHECK, "check"),
            (icon::CROSS, "x"),
            (icon::TRASH, "trash-2"),
            (icon::FOLDER, "folder-open"),
            (icon::DOWN, "chevron-down"),
            (icon::RIGHT, "chevron-right"),
            (icon::ARROW_DOWN, "arrow-down"),
            (icon::ARROW_UP, "arrow-up"),
            (icon::REFRESH, "refresh-cw"),
            (icon::MUSIC, "music"),
            (icon::PREVIOUS, "skip-back"),
            (icon::NEXT, "skip-forward"),
            (icon::SHUFFLE, "shuffle"),
            (icon::REPEAT, "repeat"),
            (icon::REPEAT_ONE, "repeat-1"),
            (icon::PENCIL, "pencil"),
            (icon::BACK, "chevron-left"),
        ] {
            assert_eq!(names[cell as usize], name);
        }
    }
}
