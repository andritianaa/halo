//! The interface in the languages beyond Chinese and English, one file per feature: a string's
//! translations sit together in one row, so a new string is one line in its feature's file. Keys
//! are the Chinese strings in the source (see `l10n`); build.rs reads these files too (the web's
//! `l10n-<code>.bin`).
mod shell;
mod folders;
mod ai;
mod editor;
mod table;
mod board;
mod sync;
mod files;
mod mobile_web;
mod agent;
mod design;
mod core;
mod common;

/// A Chinese key and its translations in [`LANGS`]'s order, "" where there is none yet.
pub type Row = (&'static str, [&'static str; 8]);
/// The languages of a row's translations, by their `language` code (`Lang::code`).
#[allow(dead_code)] // build.rs names the web's files by it
pub const LANGS: [&str; 8] = ["zh-TW", "ja", "ko", "fr", "es", "ar", "tr", "vi"];
/// Every feature's strings, in this order. A text two templates fit (`refill_any` takes the first:
/// `{} 项`, `这 {} 项`) has them both in `common`, in the order the tables always had them.
pub const ALL: [&[Row]; 13] = [ai::STRINGS, common::STRINGS, shell::STRINGS, folders::STRINGS, editor::STRINGS, table::STRINGS, board::STRINGS, sync::STRINGS, files::STRINGS, mobile_web::STRINGS, agent::STRINGS, design::STRINGS, core::STRINGS];

/// The strings of the language at `i` in [`LANGS`].
pub fn of(i: usize) -> impl Iterator<Item = (&'static str, &'static str)> {
    ALL.iter().flat_map(|f| f.iter()).filter(move |(_, t)| !t[i].is_empty()).map(move |(k, t)| (*k, t[i]))
}
