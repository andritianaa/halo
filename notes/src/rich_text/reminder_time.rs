//! A 提醒's chip: when it reads (今天, 下周一 09:00…) and its colours, painted inline by
//! `RichTextElement` (the picker: `editor::reminder`). Local days, as the reader's clock has them.

use crate::l10n::{Lang, localized, translate};
use crate::model::InlineReminder;
use crate::editor_theme::{Theme, c, craft};
use gpui::Hsla;

pub const DAY: i64 = 86_400_000;
pub const HOUR: i64 = 3_600_000;
pub const MINUTE: i64 = 60_000;
pub const WEEK: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

/// The weekday on its own (`WEEK` is also the calendar's column heads, too short for "This …" elsewhere).
pub const WEEKDAY: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

pub fn off() -> i64 {
    crate::time::local_offset() * 1000
}

/// Local day number of `t`.
pub fn day_of(t: i64) -> i64 {
    (t + off()).div_euclid(DAY)
}

/// Local midnight of the day of `t`.
pub fn day_start(t: i64) -> i64 {
    day_of(t) * DAY - off()
}

pub fn ymd(t: i64) -> (i64, u32, u32) {
    from_days(day_of(t))
}

pub fn hm(t: i64) -> (i64, i64) {
    let tod = t - day_start(t);
    (tod / HOUR, tod % HOUR / MINUTE)
}

/// The local week number (weeks start on Monday).
pub fn weeks(t: i64) -> i64 {
    (day_of(t) + 3).div_euclid(7)
}

/// The chip text (`getTimeString`): 今天 / 明天 / 昨天 / 本周X / 下周X,
/// then M月D日, then Y年M月D日 in another year; " HH:MM" when timed.
pub fn time_string(expire: i64, timed: bool, now: i64) -> String {
    time_string_for(expire, timed, now, crate::l10n::lang())
}

pub fn time_string_for(expire: i64, timed: bool, now: i64, lang: Lang) -> String {
    let (ey, em, ed) = ymd(expire);
    let (ny, nm, nd) = ymd(now);
    let (e, n) = (i64::from(ed), i64::from(nd));
    let mut s = if ey != ny {
        localized(lang, "{y}年{mo}月{d}日", || format!("{ey}年{em}月{ed}日"), || format!("{ey}-{em:02}-{ed:02}"))
    } else {
        let dw = weeks(expire) - weeks(now);
        if dw >= 2 || dw <= -1 {
            if n - e == 1 && dw == -1 && em == nm { translate("昨天", lang).into() } else { localized(lang, "{mo}月{d}日", || format!("{em}月{ed}日"), || format!("{em:02}-{ed:02}")) }
        } else if e == n {
            translate("今天", lang).into()
        } else if n - e == 1 {
            translate("昨天", lang).into()
        } else if e - n == 1 {
            translate("明天", lang).into()
        } else {
            let i = crate::time::weekday(ey, em, ed) as usize;
            // Chinese reads 下周一; elsewhere the weekday's own name fills the template.
            let w = if lang == Lang::Zh { WEEK[i] } else { translate(WEEKDAY[i], lang) };
            if dw >= 1 { localized(lang, "下周{w}", || format!("下周{w}"), || format!("Next {w}")) } else { localized(lang, "本周{w}", || format!("本周{w}"), || format!("This {w}")) }
        }
    };
    if timed {
        let (h, m) = hm(expire);
        s.push_str(&format!(" {h:02}:{m:02}"));
    }
    s
}

pub fn chip_text(r: &InlineReminder, now: i64) -> String {
    time_string(r.expire, !r.whole_day, now)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Expired,
    /// Due within a week.
    Soon,
    Later,
}

pub fn status(expire: i64, now: i64) -> Status {
    if now > expire {
        Status::Expired
    } else if expire > now && expire < now + 7 * DAY {
        Status::Soon
    } else {
        Status::Later
    }
}

/// Text and clock colours of a reminder due at `expire`.
pub fn colors(expire: i64, now: i64) -> (Hsla, Hsla) {
    // in the dark the vivid hues sit just under 4.5:1 on the page (red 4.4): lift them to read
    let (text, clock) = match status(expire, now) {
        Status::Expired => (c(craft::R400), c(craft::R400)),
        Status::Soon => (c(craft::O400), c(craft::old::O500)),
        Status::Later => (c(craft::B600), Theme::primary()),
    };
    (crate::theme::lift(text, 4.5), crate::theme::lift(clock, 3.))
}

/// (y, m, d) of a day number (days since 1970-01-01).
pub fn from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
