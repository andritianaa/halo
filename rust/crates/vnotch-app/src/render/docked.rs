//! The notch on another edge than the top: the outline of that edge, around the same content.
use super::{Frame, HEIGHT, Renderer, ShadowRow, ShellRow, WIDTH};
use crate::halo::dock::{Dock, Edge, PAD, Shape};
use image::RgbaImage;
use rayon::prelude::*;

/// What the renderer keeps to put the notch on its edge.
pub struct Docked {
    pub dock: Dock,
    /// Height of the closed notch.
    pub closed: f64,
    /// The welcome message needs the notch lying flat.
    pub flat: bool,
    pub image: RgbaImage,
    /// What the closed notch shows at rest, already upright.
    pub upright: Option<RgbaImage>,
    scratch: Vec<[u8; 4]>,
    used: usize,
}

impl Default for Docked {
    fn default() -> Self {
        Self {
            dock: Dock::default(),
            closed: 0.0,
            flat: false,
            image: RgbaImage::new(0, 0),
            upright: None,
            scratch: Vec::new(),
            used: 0,
        }
    }
}

/// One frame's shell, whichever edge it holds to.
struct Outline<'a> {
    frame: Frame,
    shape: &'a Shape,
    island_t: f64,
    scale: f64,
    shadow: bool,
    paint: ([u8; 3], Option<[u8; 3]>),
}

impl Outline<'_> {
    /// Paints one line of pixels that all lie `depth` away from the edge.
    fn line(&self, line: &mut [[u8; 4]], start: u32, depth: f64) {
        line.fill([0; 4]);
        // Past the edge is another screen, or none.
        if depth < 0.0 && self.shape.attached() {
            return;
        }
        let shadow = self
            .shadow
            .then(|| ShadowRow::new(depth, &self.frame, self.island_t));
        ShellRow::new(&self.frame, (depth, self.scale), self.island_t, shadow)
            .tinted(line, start, self.paint);
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Rounded, and never negative after the clamp"
)]
fn pixel(value: f64, limit: usize) -> usize {
    (value.round().max(0.0) as usize).min(limit)
}

fn real(value: usize) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

/// `(content - fill) * weight` over the shell.
fn lay(out: &mut [u8; 4], content: [u8; 4], fill: [u8; 3], weight: f64) {
    for i in 0..3 {
        let change = (f64::from(content[i]) - f64::from(fill[i])) * weight;
        out[i] = super::byte(f64::from(out[i]) + change);
    }
}

/// A pixel of `sheet`, from its middle.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Negative places are refused first"
)]
fn centered(sheet: &RgbaImage, x: f64, y: f64) -> Option<[u8; 4]> {
    let x = (x + f64::from(sheet.width()) * 0.5).floor();
    let y = (y + f64::from(sheet.height()) * 0.5).floor();
    (x >= 0.0 && y >= 0.0)
        .then(|| sheet.get_pixel_checked(x as u32, y as u32))
        .flatten()
        .map(|pixel| pixel.0)
}

/// The finished picture of the flat notch, read back in pixels.
struct Source<'a> {
    pixels: &'a [[u8; 4]],
    stride: usize,
    /// Its left, top, right and bottom.
    bounds: [f64; 4],
}

impl Source<'_> {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The bounds lie inside the picture"
    )]
    fn at(&self, x: f64, y: f64) -> Option<[u8; 4]> {
        let [left, top, right, bottom] = self.bounds;
        if x < left || x >= right || y < top || y >= bottom {
            return None;
        }
        self.pixels
            .get(y as usize * self.stride + x as usize)
            .copied()
            .filter(|pixel| pixel[3] == 255)
    }

    /// The closed notch turned a quarter. The cover on its left and the bars on its right stay
    /// upright, whatever is between them turns.
    fn standing(&self, x: f64, y: f64) -> Option<[u8; 4]> {
        let [left, top, right, bottom] = self.bounds;
        let half = (bottom - top) * 0.5;
        let (cx, cy) = (f64::midpoint(left, right), f64::midpoint(top, bottom));
        let ends = (right - left) * 0.5 - half;
        for middle in [-ends, ends] {
            if (y - middle).abs() < half {
                return self.at(cx + middle + x, cy + y - middle);
            }
        }
        self.at(cx + y, cy - x)
    }
}

impl Renderer {
    /// The notch's shape on its edge.
    pub fn shape(&self, frame: &Frame) -> Shape {
        Shape::new(
            self.docked.dock,
            frame,
            (self.docked.closed, self.shell_top(frame)),
            !self.docked.flat && !self.glass_enabled(),
        )
    }

    /// Whether this edge needs a picture of its own. A pill looks the same on both sides, and
    /// along the top nothing changes.
    pub fn redraws(&self) -> bool {
        match self.docked.dock.edge {
            _ if self.glass_enabled() => false,
            Edge::Top => false,
            Edge::Bottom => !self.island,
            Edge::Left | Edge::Right => true,
        }
    }

    /// Empty rows above the notch in the picture that goes to the screen, in pixels.
    pub fn pad(&self) -> u32 {
        if self.redraws() {
            u32::try_from(pixel(PAD * self.scale, usize::MAX)).unwrap_or_default()
        } else {
            0
        }
    }

    /// The picture that goes to the screen.
    pub fn output(&self) -> &RgbaImage {
        if self.redraws() {
            &self.docked.image
        } else {
            &self.surface
        }
    }

    /// Draws `docked.image` from the finished picture. Returns the rows it touched.
    pub fn redraw_docked(&mut self, frame: &Frame) -> u32 {
        let shape = self.shape(frame);
        let scale = self.scale;
        let pad = self.pad() as usize;
        let (columns, rows) = (self.surface.width(), self.surface.height());
        let size = (columns, rows + u32::try_from(pad).unwrap_or_default());
        if self.docked.image.dimensions() != size {
            self.docked.image = RgbaImage::new(size.0, size.1);
            self.docked.used = 0;
        }
        let stride = columns as usize;
        let island_t = self.island_t(frame);
        let fill = self.shell_fill(frame);
        let on_side = shape.dock.side();
        let (along, depth) = if on_side {
            (shape.height, shape.width)
        } else {
            (shape.width, shape.height)
        };
        let outline = Outline {
            frame: Frame {
                width: along,
                height: depth,
                radius: frame.radius.min(along * 0.5).min(depth * 0.5),
                glow: 0.0,
                music: None,
                volume: None,
                device: None,
                peek: None,
                compact_hover_dx: 0.0,
                shell_bounce_delta: 0.0,
                ..*frame
            },
            shape: &shape,
            island_t,
            scale,
            shadow: self.enable_shadow,
            paint: (fill, self.border),
        };
        let middle = f64::from(WIDTH) * 0.5;
        let body = real(pad) + shape.top * scale;
        let last = pixel(
            body + (shape.height + 34.0) * scale,
            self.docked.image.height() as usize,
        );
        let touched = last.max(self.docked.used);
        self.docked.used = last;
        let reach = shape.width * 0.5 + 34.0;
        let first_column = pixel((middle - reach) * scale, stride);
        let last_column = pixel((middle + reach) * scale, stride);
        let (pixels, _) = self.docked.image.as_mut().as_chunks_mut::<4>();
        pixels[..touched * stride].fill([0; 4]);
        if on_side {
            let edge = match shape.dock.edge {
                Edge::Right => (middle + shape.width * 0.5) * scale,
                _ => (middle - shape.width * 0.5) * scale,
            };
            let away = if shape.dock.edge == Edge::Right {
                -1.0
            } else {
                1.0
            };
            // The outline is drawn lying down, one line per column, then turned.
            let start = pixel(
                middle * scale - body - shape.height * 0.5 * scale,
                usize::MAX,
            );
            let start = u32::try_from(start).unwrap_or_default();
            self.docked.scratch.clear();
            self.docked
                .scratch
                .resize((last_column - first_column) * last, [0; 4]);
            self.docked
                .scratch
                .par_chunks_mut(last.max(1))
                .enumerate()
                .for_each(|(index, line)| {
                    let x = real(first_column + index) + 0.5;
                    outline.line(line, start, (x - edge) * away / scale);
                });
            for (row, line) in pixels.chunks_exact_mut(stride).take(last).enumerate() {
                for (index, out) in line[first_column..last_column].iter_mut().enumerate() {
                    *out = self.docked.scratch[index * last + row];
                }
            }
        } else {
            let start = u32::try_from(first_column).unwrap_or_default();
            pixels[..last * stride]
                .par_chunks_mut(stride)
                .enumerate()
                .for_each(|(row, line)| {
                    let y = (real(row) + 0.5 - body) / scale;
                    let line = &mut line[first_column..last_column];
                    outline.line(line, start, shape.height - y);
                });
        }

        // The border follows the new outline only.
        let inset = if self.border.is_some() {
            1.5 * scale
        } else {
            0.0
        };
        let center = middle * scale;
        let half = frame.width * 0.5 * scale - inset;
        let top = shape.top * scale;
        let source = Source {
            pixels: self.surface.as_raw().as_chunks::<4>().0,
            stride,
            bounds: [
                center - half,
                top + inset,
                center + half,
                top + frame.height * scale - inset,
            ],
        };
        let flat = shape.turn.mul_add(-2.0, 1.0).max(0.0);
        let standing = shape.turn.mul_add(2.0, -1.0).max(0.0);
        let (from_row, to_row) = (pixel(body, last), pixel(body + shape.height * scale, last));
        // Growing and shrinking keeps the content in the middle.
        let lift = (body + shape.height * 0.5 * scale - top - frame.height * 0.5 * scale).round();
        let from_column = pixel(center - shape.width * 0.5 * scale, stride);
        let to_column = pixel(center + shape.width * 0.5 * scale, stride);
        let stand = body + shape.height * 0.5 * scale;
        let upright = self.docked.upright.as_ref();
        pixels[from_row * stride..to_row * stride]
            .par_chunks_mut(stride)
            .enumerate()
            .for_each(|(index, line)| {
                let y = real(from_row + index) + 0.5;
                for (column, out) in line[from_column..to_column].iter_mut().enumerate() {
                    if out[3] != 255 {
                        continue;
                    }
                    let x = real(from_column + column) + 0.5;
                    if flat > 0.0
                        && let Some(content) = source.at(x, y - lift)
                    {
                        lay(out, content, fill, flat);
                    }
                    if standing > 0.0
                        && let Some(content) = source.standing(x - center, y - stand)
                    {
                        lay(out, content, fill, standing);
                    }
                    if standing > 0.0
                        && let Some(content) =
                            upright.and_then(|sheet| centered(sheet, x - center, y - stand))
                    {
                        lay(out, content, fill, standing);
                    }
                }
            });
        u32::try_from(touched).unwrap_or(HEIGHT)
    }
}
