//! The windows of the desktop from front to back, so that what Halo darkens never includes Halo.
use std::{cell::RefCell, collections::HashMap, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, RECT},
        Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        System::Threading::{
            GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetClassNameW, GetWindowLongPtrW, GetWindowRect,
            GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_EX_LAYERED, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT,
        },
    },
    core::BOOL,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Other,
    Halo,
    /// The notes app, a program of its own.
    Notes,
    /// A cover of Halo: it darkens the screen, or catches its clicks.
    Cover,
}

#[derive(Clone, Copy)]
pub struct Window {
    pub hwnd: HWND,
    pub area: RECT,
    pub owner: Owner,
    pub topmost: bool,
    /// Lets the pointer through, or is drawn with holes: it hides nothing for certain.
    pub clear: bool,
}

thread_local! {
    static COVERS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
    static PROGRAMS: RefCell<HashMap<u32, Owner>> = RefCell::new(HashMap::new());
}

pub fn add_cover(hwnd: HWND) {
    COVERS.with_borrow_mut(|covers| covers.push(hwnd));
    // Windows gives the number of a program that ended to another one.
    PROGRAMS.with_borrow_mut(HashMap::clear);
}

pub fn remove_cover(hwnd: HWND) {
    COVERS.with_borrow_mut(|covers| covers.retain(|&cover| cover != hwnd));
}

fn program(hwnd: HWND) -> Owner {
    let mut id = 0;
    // SAFETY: Writes one number for a window that may already be gone.
    unsafe { GetWindowThreadProcessId(hwnd, &raw mut id) };
    // SAFETY: Only reads a number.
    if id == unsafe { GetCurrentProcessId() } {
        return Owner::Halo;
    }
    PROGRAMS.with_borrow_mut(|known| {
        *known.entry(id).or_insert_with(|| {
            let mut path = [0_u16; 1024];
            let mut length = 1024;
            // SAFETY: The buffer and its length are live; the handle is closed here.
            let read = unsafe {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
                if process.is_null() {
                    return Owner::Other;
                }
                let read =
                    QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &raw mut length);
                CloseHandle(process);
                read
            };
            let path = String::from_utf16_lossy(&path[..length as usize]);
            let name = path.rsplit('\\').next().unwrap_or_default();
            if read != 0 && name.eq_ignore_ascii_case(super::notes::EXECUTABLE) {
                Owner::Notes
            } else {
                Owner::Other
            }
        })
    })
}

/// Every window on show, the front one first.
pub fn desktop() -> Vec<Window> {
    unsafe extern "system" fn add(hwnd: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `desktop` passes its own list, and waits for the end of the calls.
        let list = unsafe { &mut *(list as *mut Vec<Window>) };
        let mut area = RECT::default();
        // SAFETY: Only reads the state of a window.
        let style = unsafe {
            if IsWindowVisible(hwnd) == 0
                || IsIconic(hwnd) != 0
                || GetWindowRect(hwnd, &raw mut area) == 0
            {
                return 1;
            }
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32
        };
        if area.right > area.left && area.bottom > area.top {
            let cover = COVERS.with_borrow(|covers| covers.contains(&hwnd));
            list.push(Window {
                hwnd,
                area,
                owner: if cover { Owner::Cover } else { program(hwnd) },
                topmost: style & WS_EX_TOPMOST != 0,
                clear: style & (WS_EX_TRANSPARENT | WS_EX_LAYERED) != 0,
            });
        }
        1
    }
    let mut list: Vec<Window> = Vec::new();
    // SAFETY: The list outlives this synchronous call.
    unsafe { EnumWindows(Some(add), &raw mut list as LPARAM) };
    list
}

impl Window {
    fn ours(&self) -> bool {
        matches!(self.owner, Owner::Halo | Owner::Notes)
    }

    /// Windows keeps some windows "visible" that nobody sees, such as those of another desktop.
    fn cloaked(&self) -> bool {
        let mut cloaked = 0_u32;
        // SAFETY: Writes one number.
        unsafe {
            DwmGetWindowAttribute(
                self.hwnd,
                DWMWA_CLOAKED as u32,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
        };
        cloaked != 0
    }

    /// Without the invisible border Windows adds around a window.
    fn frame(&self) -> RECT {
        let mut frame = RECT::default();
        // SAFETY: Writes one rectangle.
        let read = unsafe {
            DwmGetWindowAttribute(
                self.hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&raw mut frame).cast(),
                size_of::<RECT>() as u32,
            )
        };
        if read == 0 && frame.right > frame.left {
            frame
        } else {
            self.area
        }
    }

    fn is_settings(&self) -> bool {
        let mut name = [0_u16; 64];
        // SAFETY: The buffer and its length are live.
        let length = unsafe { GetClassNameW(self.hwnd, name.as_mut_ptr(), 64) };
        let length = usize::try_from(length).unwrap_or(0);
        String::from_utf16_lossy(&name[..length]) == "VNotchNativeSettings"
    }
}

/// Where the windows that stay in front of all others end.
fn front(list: &[Window]) -> usize {
    list.iter()
        .rposition(|window| window.topmost && window.owner != Owner::Cover)
        .map_or(0, |last| last + 1)
}

/// What `cover` has to be put behind, when it is in front of a window of Halo or not shown yet.
/// Null puts it in front of everything: nothing of Halo is there.
pub fn behind(list: &[Window], cover: HWND) -> Option<HWND> {
    let lowest = list[..front(list)].iter().rposition(Window::ours);
    match list.iter().position(|window| window.hwnd == cover) {
        Some(place) if lowest.is_none_or(|lowest| lowest < place) => None,
        _ => Some(lowest.map_or(null_mut(), |lowest| list[lowest].hwnd)),
    }
}

/// The window of Halo that a cover cannot go behind, because other apps may be in front of it:
/// where it is, and what hides a part of it.
pub type Spared = (RECT, Vec<RECT>);

pub fn spared(list: &[Window]) -> Vec<Spared> {
    let front = front(list);
    let mut spared = Vec::new();
    for (place, window) in list.iter().enumerate().skip(front) {
        let wanted = match window.owner {
            Owner::Notes => !window.clear,
            Owner::Halo => window.is_settings(),
            _ => false,
        };
        if wanted && !window.cloaked() {
            let hidden = list[..place]
                .iter()
                .filter(|other| other.owner == Owner::Other && !other.clear && !other.cloaked())
                .map(Window::frame)
                .collect();
            spared.push((window.frame(), hidden));
        }
    }
    spared
}

/// Whether something that takes the pointer is in front of one of `mine`.
pub fn overtaken(list: &[Window], mine: &[HWND]) -> bool {
    let last = list.iter().rposition(|window| mine.contains(&window.hwnd));
    last.is_some_and(|last| {
        list[..last].iter().any(|window| {
            !mine.contains(&window.hwnd)
                && (window.ours() || window.owner == Owner::Other && !window.clear)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(id: usize, owner: Owner, topmost: bool) -> Window {
        Window {
            hwnd: id as HWND,
            area: RECT::default(),
            owner,
            topmost,
            clear: false,
        }
    }

    #[test]
    fn a_cover_goes_behind_everything_of_halo_that_stays_in_front() {
        let (notch, bar, taskbar) = (
            window(1, Owner::Halo, true),
            window(2, Owner::Halo, true),
            window(3, Owner::Other, true),
        );
        let (cover, app) = (
            window(9, Owner::Cover, true),
            window(4, Owner::Other, false),
        );
        let of = |list: &[Window]| behind(list, cover.hwnd).map(|hwnd| hwnd as usize);
        assert_eq!(of(&[notch, bar, taskbar, app]), Some(2), "not shown yet");
        assert_eq!(
            of(&[cover, notch, bar, app]),
            Some(2),
            "in front of the notch"
        );
        assert_eq!(of(&[notch, cover, bar, app]), Some(2));
        assert_eq!(of(&[notch, bar, cover, app]), None, "already there");
        assert_eq!(of(&[taskbar, app]), Some(0), "nothing of Halo");
        // Settings belongs to the notch, and comes with it in front without saying so.
        let settings = window(5, Owner::Halo, false);
        assert_eq!(of(&[cover, settings, notch, app]), Some(1));
        // The notes are an ordinary window: a cover stays in front of the others.
        let notes = window(6, Owner::Notes, false);
        assert_eq!(of(&[notch, cover, app, notes]), None);
    }

    #[test]
    #[ignore = "Wakes a running Halo up, as after the sleep of the PC"]
    fn wake_the_notch() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_POWERBROADCAST};
        for window in desktop() {
            if window.topmost && window.clear {
                // PBT_APMSUSPEND, then PBT_APMRESUMEAUTOMATIC and PBT_APMRESUMESUSPEND.
                for event in [4, 18, 7] {
                    // SAFETY: Only posts a message that holds no address.
                    unsafe { PostMessageW(window.hwnd, WM_POWERBROADCAST, event, 0) };
                }
                println!("woken {:x}", window.hwnd as usize);
            }
        }
    }

    #[test]
    #[ignore = "Lists the windows of the desktop, to check a running Halo"]
    fn order_of_the_desktop() {
        for window in desktop() {
            let RECT {
                left,
                top,
                right,
                bottom,
            } = window.area;
            println!(
                "{:x} {left},{top} {}x{} front {} clear {}",
                window.hwnd as usize,
                right - left,
                bottom - top,
                window.topmost,
                window.clear
            );
        }
    }

    #[test]
    fn the_selector_notices_what_came_in_front() {
        let (notch, bar, app) = (
            window(1, Owner::Halo, true),
            window(2, Owner::Halo, true),
            window(3, Owner::Other, false),
        );
        let mine = [bar.hwnd];
        assert!(overtaken(&[notch, bar, app], &mine));
        assert!(!overtaken(&[bar, notch, app], &mine));
        assert!(!overtaken(&[notch, app], &mine), "not shown");
    }
}
