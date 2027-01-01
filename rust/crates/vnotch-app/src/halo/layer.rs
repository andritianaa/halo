//! The two kinds of window Halo floats over the desktop, both owned by the Halo thread:
//! [`Layer`] shows a drawn picture with per-pixel alpha, [`Solid`] one flat colour cut to a shape.
use super::stack;
use crate::{
    Result,
    canvas::{Canvas, Color, Target},
    clock::Clip,
    text::Font,
};
use halo_core::overlay::Rect;
use image::RgbaImage;
use std::{cell::RefCell, collections::VecDeque, io, ptr::null_mut, sync::OnceLock};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
            CombineRgn, CreateCompatibleDC, CreateDIBSection, CreateEllipticRgn, CreateRectRgn,
            CreateRoundRectRgn, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC, DeleteObject, FillRect,
            GetClipBox, HBITMAP, HDC, HGDIOBJ, HRGN, RGN_DIFF, SelectObject, SetWindowRgn,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE},
            WindowsAndMessaging::{
                CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_HWNDPARENT,
                GWLP_USERDATA, GetForegroundWindow, GetWindowLongPtrW, HWND_TOPMOST, IDC_CROSS,
                IDC_HAND, LWA_ALPHA, LoadCursorW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
                SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetLayeredWindowAttributes,
                SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
                WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCREATE,
                WM_RBUTTONDOWN, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::w,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Press,
    Move,
    Release,
    Cancel,
}

thread_local! {
    static INPUT: RefCell<VecDeque<Input>> = const { RefCell::new(VecDeque::new()) };
}

pub fn take_input() -> Option<Input> {
    INPUT.with_borrow_mut(VecDeque::pop_front)
}

thread_local! {
    static CLICKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a picture from [`Layer::button`] was clicked since the last call.
pub fn take_click() -> bool {
    CLICKED.take()
}

/// Marks the window of a [`Layer::button`], where a [`Solid`] keeps its colour.
const BUTTON: u32 = 1 << 24;

pub fn clear_input() {
    INPUT.with_borrow_mut(VecDeque::clear);
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let push = |input| INPUT.with_borrow_mut(|queue| queue.push_back(input));
    // SAFETY: Reads what `create` stored in this window.
    if unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } == BUTTON as isize {
        match message {
            WM_LBUTTONUP => {
                CLICKED.set(true);
                return 0;
            }
            WM_SETCURSOR => {
                // SAFETY: A cursor that comes with Windows.
                unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
                return 1;
            }
            WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_RBUTTONDOWN => return 0,
            _ => {}
        }
    }
    // SAFETY: Runs on the thread that owns `hwnd`. WM_NCCREATE carries a valid CREATESTRUCTW,
    // WM_ERASEBKGND a valid device context.
    unsafe {
        match message {
            WM_NCCREATE => {
                let create = &*(lparam as *const CREATESTRUCTW);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
            }
            WM_ERASEBKGND => {
                let mut area = Default::default();
                GetClipBox(wparam as HDC, &raw mut area);
                let color = u32::try_from(GetWindowLongPtrW(hwnd, GWLP_USERDATA)).unwrap_or(0);
                let brush = CreateSolidBrush(color);
                FillRect(wparam as HDC, &raw const area, brush);
                DeleteObject(brush);
                return 1;
            }
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                push(Input::Press);
                return 0;
            }
            WM_MOUSEMOVE => {
                push(Input::Move);
                return 0;
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                push(Input::Release);
                return 0;
            }
            WM_RBUTTONDOWN => {
                push(Input::Cancel);
                return 0;
            }
            WM_KEYDOWN if wparam == usize::from(VK_ESCAPE) => {
                push(Input::Cancel);
                return 0;
            }
            WM_SETCURSOR => {
                SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
                return 1;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, message, wparam, lparam)
    }
}

fn create(interactive: bool, color: u32) -> Result<HWND> {
    static CLASS: OnceLock<u16> = OnceLock::new();
    let mut style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    if !interactive {
        style |= WS_EX_TRANSPARENT;
    }
    // SAFETY: The class, its name and its procedure live as long as the process.
    let hwnd = unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let atom = *CLASS.get_or_init(|| {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: w!("HaloLayer"),
                ..Default::default()
            })
        });
        if atom == 0 {
            return Err(io::Error::other("Halo window class could not be registered").into());
        }
        CreateWindowExW(
            style,
            w!("HaloLayer"),
            w!("Halo"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            color as usize as *const _,
        )
    };
    if hwnd.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    Ok(hwnd)
}

fn raise(hwnd: HWND) {
    // SAFETY: Only changes the order of a window owned by this thread.
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        )
    };
}

/// Keeps these in front of everything else, the last one first. Without a need, nothing moves.
pub fn keep_in_front(catch: &Solid, pictures: &[&Layer]) {
    let mut mine = vec![catch.hwnd];
    mine.extend(pictures.iter().map(|layer| layer.hwnd));
    if stack::overtaken(&stack::desktop(), &mine) {
        mine.into_iter().for_each(raise);
    }
}

/// The same for one picture.
pub fn keep_picture_in_front(picture: &Layer) {
    if stack::overtaken(&stack::desktop(), &[picture.hwnd]) {
        picture.raise();
    }
}

/// A window showing one picture. Those from [`Layer::new`] let clicks through, those from
/// [`Layer::button`] take them.
pub struct Layer {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u8,
    size: (u32, u32),
}

impl Layer {
    pub fn new() -> Result<Self> {
        create(false, 0).and_then(Self::adopt)
    }

    /// A picture that can be clicked: see [`take_click`].
    pub fn button() -> Result<Self> {
        CLICKED.set(false);
        create(true, BUTTON).and_then(Self::adopt)
    }

    /// Takes over a layered window made elsewhere on this thread, and destroys it in the end.
    pub fn adopt(hwnd: HWND) -> Result<Self> {
        // SAFETY: A memory device context owned by this value.
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        let layer = Self {
            hwnd,
            dc,
            bitmap: null_mut(),
            original: null_mut(),
            bits: null_mut(),
            size: (0, 0),
        };
        if dc.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        Ok(layer)
    }

    fn release_bitmap(&mut self) {
        if !self.bitmap.is_null() {
            // SAFETY: Deselect the bitmap this value created before deleting it.
            unsafe {
                SelectObject(self.dc, self.original);
                DeleteObject(self.bitmap);
            }
            self.bitmap = null_mut();
            self.bits = null_mut();
        }
    }

    fn resize(&mut self, (width, height): (u32, u32)) -> Result<()> {
        if self.size == (width, height) && !self.bitmap.is_null() {
            return Ok(());
        }
        self.release_bitmap();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>())?,
                biWidth: i32::try_from(width)?,
                // Negative: rows run from the top, like the image.
                biHeight: -i32::try_from(height)?,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        // SAFETY: `info` describes a 32-bit bitmap; `bits` receives memory the bitmap owns.
        unsafe {
            let bitmap = CreateDIBSection(
                self.dc,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                null_mut(),
                0,
            );
            if bitmap.is_null() || bits.is_null() {
                return Err(io::Error::last_os_error().into());
            }
            self.original = SelectObject(self.dc, bitmap);
            self.bitmap = bitmap;
        }
        self.bits = bits.cast();
        self.size = (width, height);
        Ok(())
    }

    /// Shows a premultiplied picture with its top-left corner at `(x, y)` on the screen.
    pub fn present(&mut self, image: &RgbaImage, (x, y): (i32, i32), opacity: f64) -> Result<()> {
        let (width, height) = image.dimensions();
        self.resize((width, height))?;
        let source = image.as_raw();
        // SAFETY: The bitmap was just sized to exactly this image, four bytes per pixel.
        let target = unsafe { std::slice::from_raw_parts_mut(self.bits, source.len()) };
        let (target, _) = target.as_chunks_mut::<4>();
        for (to, from) in target.iter_mut().zip(source.as_chunks::<4>().0) {
            to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
        }
        let position = POINT { x, y };
        let origin = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: i32::try_from(width)?,
            cy: i32::try_from(height)?,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: crate::render::byte(opacity.clamp(0.0, 1.0) * 255.0),
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: Every pointer refers to a live local and the device context holds the bitmap.
        unsafe {
            if UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &raw const position,
                &raw const size,
                self.dc,
                &raw const origin,
                0,
                &raw const blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(io::Error::last_os_error().into());
            }
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(())
    }

    pub fn hide_from_captures(&self, hidden: bool) {
        crate::window::apply_visibility(self.hwnd, hidden);
    }

    /// Ties this picture to a cover: Windows then never puts the cover in front of it, even when
    /// the cover becomes the active window.
    pub fn keep_above(&self, cover: &Solid) {
        // SAFETY: Both windows belong to this thread.
        unsafe { SetWindowLongPtrW(self.hwnd, GWLP_HWNDPARENT, cover.hwnd as isize) };
    }

    /// In front of every other window, without taking the keyboard.
    pub fn raise(&self) {
        raise(self.hwnd);
    }

    pub fn hide(&self) {
        // SAFETY: Hides a window owned by this thread.
        unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        self.release_bitmap();
        // SAFETY: Both objects belong to this value, on the thread that created them.
        unsafe {
            DeleteDC(self.dc);
            DestroyWindow(self.hwnd);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hole {
    None,
    Circle { x: i32, y: i32, radius: i32 },
    Box(Rect),
}

/// One flat colour over a rectangle of the screen, with an optional see-through hole.
/// Windows composes it, so covering a 4K screen costs no drawing at all.
pub struct Solid {
    hwnd: HWND,
    shaded: RefCell<Option<Shade>>,
}

/// What a cover shows: its place, its hole, its strength and the windows it spares.
type Shade = (Rect, Hole, u8, Vec<Place>);

/// A window that is spared, and what hides a part of it: left, top, right and bottom.
type Place = ([i32; 4], Vec<[i32; 4]>);

/// A rectangle of the screen with its hole, from its own corner.
fn area_without(area: Rect, hole: Hole) -> HRGN {
    // SAFETY: The caller takes the region; the one of the hole is deleted here.
    unsafe {
        let cut = match hole {
            Hole::None => null_mut(),
            Hole::Circle { x, y, radius } => {
                let (x, y) = (x - area.x, y - area.y);
                CreateEllipticRgn(x - radius, y - radius, x + radius, y + radius)
            }
            Hole::Box(inner) => {
                let (x, y) = (inner.x - area.x, inner.y - area.y);
                CreateRectRgn(x, y, x + inner.w, y + inner.h)
            }
        };
        let shape = CreateRectRgn(0, 0, area.w, area.h);
        if !cut.is_null() {
            CombineRgn(shape, shape, cut, RGN_DIFF);
            DeleteObject(cut);
        }
        shape
    }
}

impl Solid {
    pub fn new(interactive: bool, [r, g, b]: Color) -> Result<Self> {
        let color = u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16;
        let hwnd = create(interactive, color)?;
        stack::add_cover(hwnd);
        Ok(Self {
            hwnd,
            shaded: RefCell::new(None),
        })
    }

    /// Makes this window the active one, and gives the one that was. `None` when it already is.
    pub fn activate(&self) -> Option<HWND> {
        // SAFETY: Both calls only read or change which window is active.
        unsafe {
            let before = GetForegroundWindow();
            (before != self.hwnd).then(|| {
                SetForegroundWindow(self.hwnd);
                before
            })
        }
    }

    /// Darkens a part of the screen, but nothing of Halo: this goes behind the notch and all
    /// that floats with it, and leaves out the windows that other apps may cover. To be called
    /// again while it shows, since windows move.
    pub fn shade(&self, area: Rect, hole: Hole, opacity: f64) {
        let list = stack::desktop();
        let sides = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let spared: Vec<_> = stack::spared(&list)
            .into_iter()
            .map(|(window, hidden)| (sides(window), hidden.into_iter().map(sides).collect()))
            .collect();
        let alpha = crate::render::byte(opacity.clamp(0.0, 1.0) * 255.0);
        let wanted = (area, hole, alpha, spared);
        let behind = stack::behind(&list, self.hwnd);
        if behind.is_none() && self.shaded.borrow().as_ref() == Some(&wanted) {
            return;
        }
        // SAFETY: The window belongs to this thread. SetWindowRgn takes ownership of `shape`.
        unsafe {
            let shape = area_without(area, hole);
            for ([left, top, right, bottom], hidden) in &wanted.3 {
                const ROUND: i32 = 18;
                let (x, y) = (area.x, area.y);
                let window = CreateRoundRectRgn(
                    left - x,
                    top - y,
                    right - x + 1,
                    bottom - y + 1,
                    ROUND,
                    ROUND,
                );
                for [left, top, right, bottom] in hidden {
                    let other = CreateRectRgn(left - x, top - y, right - x, bottom - y);
                    CombineRgn(window, window, other, RGN_DIFF);
                    DeleteObject(other);
                }
                CombineRgn(shape, shape, window, RGN_DIFF);
                DeleteObject(window);
            }
            SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA);
            SetWindowRgn(self.hwnd, shape, 1);
            let keep = if behind.is_none() { SWP_NOZORDER } else { 0 };
            SetWindowPos(
                self.hwnd,
                behind
                    .filter(|hwnd| !hwnd.is_null())
                    .unwrap_or(HWND_TOPMOST),
                area.x,
                area.y,
                area.w,
                area.h,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW | keep,
            );
        }
        *self.shaded.borrow_mut() = Some(wanted);
    }

    /// In front of every other window, without taking the keyboard.
    pub fn raise(&self) {
        raise(self.hwnd);
    }

    pub fn show(&self, area: Rect, hole: Hole, opacity: f64) {
        let alpha = crate::render::byte(opacity.clamp(0.0, 1.0) * 255.0);
        // SAFETY: The window belongs to this thread. SetWindowRgn takes ownership of `shape`.
        unsafe {
            let shape = area_without(area, hole);
            SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA);
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                area.x,
                area.y,
                area.w,
                area.h,
                SWP_NOACTIVATE,
            );
            SetWindowRgn(self.hwnd, shape, 1);
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

impl Drop for Solid {
    fn drop(&mut self) {
        stack::remove_cover(self.hwnd);
        // SAFETY: Destroyed on the thread that created it.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Gives the keyboard back to a window that had it.
pub fn reactivate(hwnd: HWND) {
    // SAFETY: A window that is gone only makes the call fail.
    unsafe { SetForegroundWindow(hwnd) };
}

/// Draws a rounded card of `size` logical pixels; everything outside its corners is transparent.
pub fn card(
    (width, height): (f64, f64),
    (radius, color): (f64, Color),
    (font, scale): (&mut Font, f64),
    draw: impl FnOnce(&mut Canvas<'_>) -> Result<()>,
) -> Result<RgbaImage> {
    let pixels = |value: f64| crate::canvas::pixel_bound((value * scale).ceil()).max(1);
    let (columns, rows) = (pixels(width), pixels(height));
    let [r, g, b] = color;
    let mut image = RgbaImage::from_pixel(columns, rows, image::Rgba([r, g, b, 255]));
    draw(&mut Canvas {
        target: Target {
            clip: Clip {
                left: 0,
                top: 0,
                right: columns,
                bottom: rows,
            },
            image: &mut image,
            origin: (0.0, 0.0),
            scale,
            opacity: 1.0,
        },
        font,
    })?;
    round_corners(&mut image, radius * scale);
    Ok(image)
}

/// Replaces alpha with the coverage of a rounded rectangle and premultiplies the colours.
fn round_corners(image: &mut RgbaImage, radius: f64) {
    let half = (
        f64::from(image.width()) / 2.0,
        f64::from(image.height()) / 2.0,
    );
    let radius = radius.min(half.0).min(half.1);
    let straight = |at: u32, half: f64| (f64::from(at) + 0.5 - half).abs() <= half - radius;
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        if straight(x, half.0) || straight(y, half.1) {
            pixel.0[3] = 255;
            continue;
        }
        let dx = ((f64::from(x) + 0.5 - half.0).abs() - half.0 + radius).max(0.0);
        let dy = ((f64::from(y) + 0.5 - half.1).abs() - half.1 + radius).max(0.0);
        let coverage = (radius + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0);
        for channel in &mut pixel.0[..3] {
            *channel = crate::render::byte(f64::from(*channel) * coverage);
        }
        pixel.0[3] = crate::render::byte(255.0 * coverage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_have_clear_corners_and_a_solid_middle() {
        let mut image = RgbaImage::from_pixel(40, 20, image::Rgba([200, 100, 50, 255]));
        round_corners(&mut image, 10.0);
        assert_eq!(image.get_pixel(0, 0).0, [0; 4]);
        assert_eq!(image.get_pixel(39, 19).0, [0; 4]);
        assert_eq!(image.get_pixel(20, 10).0, [200, 100, 50, 255]);
        assert_eq!(image.get_pixel(20, 0).0[3], 255);
    }

    #[test]
    fn a_veil_shows_behind_the_windows_of_halo() -> Result<()> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GetWindow};
        let below = |mut at: HWND, wanted: HWND| {
            while !at.is_null() {
                // SAFETY: Only walks the order of the windows.
                at = unsafe { GetWindow(at, GW_HWNDNEXT) };
                if at == wanted {
                    return true;
                }
            }
            false
        };
        let picture = RgbaImage::from_pixel(40, 20, image::Rgba([255; 4]));
        let (mut notch, mut label) = (Layer::new()?, Layer::new()?);
        notch.present(&picture, (10, 10), 1.0)?;
        let (veil, catch) = (Solid::new(false, [0; 3])?, Solid::new(true, [0; 3])?);
        let screen = Rect::new(0, 0, 300, 200);
        for _ in 0..3 {
            veil.shade(screen, Hole::None, 0.45);
            assert!(below(notch.hwnd, veil.hwnd));
        }
        catch.show(screen, Hole::None, 1.0 / 255.0);
        label.present(&picture, (20, 10), 1.0)?;
        // The notch often puts itself back in front.
        notch.raise();
        veil.shade(screen, Hole::Box(Rect::new(50, 50, 20, 20)), 0.45);
        keep_in_front(&catch, &[&label]);
        assert!(below(label.hwnd, catch.hwnd) && below(catch.hwnd, notch.hwnd));
        assert!(below(notch.hwnd, veil.hwnd));
        Ok(())
    }

    #[test]
    fn a_button_reports_its_click_once_and_other_pictures_none() -> Result<()> {
        use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;
        let (button, plain) = (Layer::button()?, Layer::new()?);
        // SAFETY: Both windows belong to this thread.
        let click = |layer: &Layer| unsafe {
            SendMessageW(layer.hwnd, WM_LBUTTONDOWN, 0, 0);
            SendMessageW(layer.hwnd, WM_LBUTTONUP, 0, 0);
        };
        clear_input();
        click(&button);
        assert!(take_click() && !take_click());
        // The area selector must not take it for its own.
        assert_eq!(take_input(), None);
        click(&plain);
        assert!(!take_click());
        clear_input();
        Ok(())
    }

    #[test]
    fn a_card_stays_in_front_of_its_cover() -> Result<()> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GetWindow};
        let (cover, mut card) = (Solid::new(true, [0; 3])?, Layer::new()?);
        card.keep_above(&cover);
        let image = RgbaImage::from_pixel(20, 20, image::Rgba([10, 20, 30, 255]));
        let in_front = |card: &Layer| {
            // SAFETY: Walks down the windows of the desktop.
            let mut below = unsafe { GetWindow(card.hwnd, GW_HWNDNEXT) };
            while !below.is_null() && below != cover.hwnd {
                below = unsafe { GetWindow(below, GW_HWNDNEXT) };
            }
            !below.is_null()
        };
        for _ in 0..2 {
            cover.show(Rect::new(0, 0, 200, 200), Hole::None, 0.86);
            card.present(&image, (90, 90), 1.0)?;
            card.raise();
            assert!(in_front(&card));
            cover.activate();
            assert!(in_front(&card));
        }
        Ok(())
    }

    #[test]
    fn a_layer_shows_pictures_of_changing_size() -> Result<()> {
        let mut layer = Layer::new()?;
        for size in [8, 32, 16] {
            let image = RgbaImage::from_pixel(size, size, image::Rgba([10, 20, 30, 255]));
            layer.present(&image, (0, 0), 0.0)?;
            // SAFETY: `present` just filled a bitmap at least this large.
            let first = unsafe { std::slice::from_raw_parts(layer.bits, 4) };
            assert_eq!(first, [30, 20, 10, 255]);
        }
        layer.hide();
        Ok(())
    }
}
