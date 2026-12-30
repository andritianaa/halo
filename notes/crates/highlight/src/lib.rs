//! Code colouring for the editor (T68): `language` says which grammar a file takes, `Grammar::load` reads it (off the
//! window's thread: tens of milliseconds for the largest), `Lines` keeps every line's colours and does again only
//! what an edit changed.

use irosashi::{HighlighterBuilder, ScopeListId, Session, StateStack, TokenizeOptions};
use std::collections::HashMap;
use std::ops::Range;
use std::time::{Duration, Instant};

include!(concat!(env!("OUT_DIR"), "/tables.rs"));

/// A line longer than this is not coloured (a minified bundle).
const LONGEST: usize = 10_000;

/// What a word is, as the code blocks' colours name it (`fdl_core::highlight::Tok`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class { Comment, Keyword, Literal, String, Number, BuiltIn, Type, Title, Tag, Attr }

/// The grammar for a file, by its name, else by a script's `#!` line; `None` stays plain.
pub fn language(name: &str, first_line: &str) -> Option<&'static str> {
    let (name, find) = (name.to_lowercase(), |k: &str| NAMES.iter().find(|(n, _)| *n == k).map(|(_, g)| *g));
    if let Some(g) = find(&format!("={name}")) { return Some(g) }
    if let Some((_, e)) = name.rsplit_once('.') && let Some(g) = find(e) { return Some(g) }
    let run = first_line.strip_prefix("#!")?;
    // `/usr/bin/env -S python3 -u`, `/bin/bash -e`
    let run = run.split_whitespace().map(|w| w.rsplit('/').next().unwrap_or(w)).find(|w| *w != "env" && !w.starts_with('-') && !w.contains('='))?;
    match run.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.') {
        "sh" | "bash" | "zsh" | "ksh" | "dash" => find("sh"),
        "python" | "uv" => find("py"),
        "node" => find("js"),
        "deno" | "bun" | "tsx" => find("ts"),
        "ruby" => find("rb"),
        "perl" => find("pl"),
        "php" => find("php"),
        "lua" => find("lua"),
        "fish" => find("fish"),
        "osascript" => find("applescript"),
        _ => None,
    }
}

/// A grammar read and ready, with those it embeds.
pub struct Grammar(Session);

impl Grammar {
    pub fn load(name: &str) -> Option<Self> {
        let (mut b, mut todo, mut had) = (HighlighterBuilder::without_bundled_assets(), vec![name], vec![]);
        while let Some(n) = todo.pop() {
            if had.contains(&n) { continue }
            had.push(n);
            let (_, deps, z) = GRAMMARS.iter().find(|g| g.0 == n)?;
            b = b.grammar(n, miniz_oxide::inflate::decompress_to_vec(z).ok()?).ok()?;
            todo.extend(deps.iter());
        }
        Some(Self(b.build().ok()?.session(name).ok()?))
    }
}

struct Row {
    /// Each run's end in the line, and what it is.
    runs: Box<[(u32, Option<Class>)]>,
    /// The state after it, what the next line starts from; `None` before it was first done.
    after: Option<StateStack>,
    /// To be done (again): its words changed, or the state it starts from.
    stale: bool,
}

impl Row { fn new() -> Self { Row { runs: Box::default(), after: None, stale: true } } }

/// A text's lines and their colours.
pub struct Lines { session: Session, start: StateStack, rows: Vec<Row>, from: usize, classes: HashMap<ScopeListId, Option<Class>> }

impl Lines {
    pub fn new(g: Grammar, count: usize) -> Self {
        let start = g.0.initial_state();
        Lines { session: g.0, start, rows: (0..count).map(|_| Row::new()).collect(), from: 0, classes: HashMap::new() }
    }

    pub fn count(&self) -> usize { self.rows.len() }

    /// Lines `rows` became `now` lines.
    pub fn edit(&mut self, rows: Range<usize>, now: usize) {
        let (a, b) = (rows.start.min(self.rows.len()), rows.end.min(self.rows.len()));
        // the state after the last one stays known: where it comes out the same, the lines below are left as they are
        let after = b.checked_sub(1).filter(|_| b > a).and_then(|i| self.rows[i].after.take());
        self.rows.splice(a..b, (0..now).map(|_| Row::new()));
        if now > 0 { self.rows[a + now - 1].after = after } else if let Some(r) = self.rows.get_mut(a) { r.stale = true }
        self.from = self.from.min(a);
    }

    /// Goes on for `most`, from the first line to be done; `line` gives a line's words without its end. True when all are done.
    pub fn run(&mut self, mut line: impl FnMut(usize) -> String, most: Duration) -> bool {
        let began = Instant::now();
        loop {
            while self.rows.get(self.from).is_some_and(|r| !r.stale) { self.from += 1 }
            let i = self.from;
            if i >= self.rows.len() { return true }
            let before = i.checked_sub(1).and_then(|p| self.rows[p].after.clone()).unwrap_or_else(|| self.start.clone());
            let r = self.session.tokenize_line(&line(i), &before, i == 0, TokenizeOptions { max_line_length: Some(LONGEST) });
            let mut runs: Vec<(u32, Option<Class>)> = Vec::with_capacity(r.tokens.len());
            for t in &r.tokens {
                let c = *self.classes.entry(t.scopes).or_insert_with(|| class(&self.session.scope_names(t.scopes)));
                match runs.last_mut() { Some(l) if l.1 == c => l.0 = t.end as u32, _ => runs.push((t.end as u32, c)) }
            }
            let row = &mut self.rows[i];
            let same = row.after.as_ref() == Some(&r.state);
            *row = Row { runs: runs.into(), after: Some(r.state), stale: false };
            if !same && let Some(n) = self.rows.get_mut(i + 1) { n.stale = true }
            self.from += 1;
            if began.elapsed() >= most { return self.from >= self.rows.len() }
        }
    }

    /// A line's runs: each one's end in it, and what it is.
    pub fn runs(&self, row: usize) -> &[(u32, Option<Class>)] { self.rows.get(row).map_or(&[], |r| &r.runs) }
}

/// What the innermost scope that says something makes of a word.
fn class(scopes: &[&str]) -> Option<Class> {
    use Class::*;
    // the first that fits; `None` ends it: plain, whatever is around it
    const KINDS: &[(&str, Option<Class>)] = &[
        ("comment", Some(Comment)), ("punctuation.definition.comment", Some(Comment)),
        ("meta.template.expression", None), ("meta.embedded", None), ("meta.interpolation", None), ("source", None), ("text", None),
        ("punctuation.definition.template-expression", Some(Keyword)), ("punctuation.section.embedded", Some(Keyword)),
        ("constant.character.escape", Some(Literal)), ("constant.numeric", Some(Number)), ("constant", Some(Literal)),
        ("keyword.operator.new", Some(Keyword)), ("keyword.operator.expression", Some(Keyword)), ("keyword.operator.logical.python", Some(Keyword)), ("keyword.operator.word", Some(Keyword)),
        ("keyword.other.unit", Some(Number)), ("keyword.operator", None), ("keyword", Some(Keyword)),
        ("storage.type.primitive", Some(Type)), ("storage.type.java", Some(Type)), ("storage.type.generic", Some(Type)), ("storage.type.built-in", Some(Type)), ("storage", Some(Keyword)),
        ("variable.language", Some(Keyword)), ("support.type.property-name", Some(Attr)), ("support.variable", None), ("support.constant", Some(Literal)),
        ("support.function", Some(BuiltIn)), ("support.type", Some(Type)), ("support.class", Some(Type)),
        ("entity.name.function", Some(Title)), ("entity.name.tag.yaml", Some(Attr)), ("entity.name.tag", Some(Tag)), ("entity.other.attribute-name", Some(Attr)),
        ("entity.name.section", Some(Title)), ("entity.name", Some(Type)), ("entity.other.inherited-class", Some(Type)),
        ("markup.heading", Some(Title)), ("markup.inserted", Some(String)), ("markup.deleted", Some(Keyword)), ("meta.diff.range", Some(Type)), ("meta.diff.header", Some(Title)),
        ("string.unquoted.plain.out.yaml", None), ("string", Some(String)),
    ];
    let under = |s: &str, k: &str| s.strip_prefix(k).is_some_and(|r| r.is_empty() || r.starts_with('.'));
    scopes.iter().rev().find_map(|s| KINDS.iter().find(|(k, _)| under(s, k)).map(|(_, c)| *c)).flatten()
}

/// What can fold, by indentation as VS Code does without a language server: the line that stays, and the last one
/// hidden under it (a closing bracket's own line shows). `lines`: each one's indent, `None` for a blank one.
pub fn folds(lines: impl Iterator<Item = Option<u32>>) -> Vec<(usize, usize)> {
    let (mut open, mut out, mut last): (Vec<(u32, usize)>, _, usize) = (vec![], vec![], 0);
    let mut close = |open: &mut Vec<(u32, usize)>, to: u32, last: usize| while let Some(&(d, at)) = open.last() && d >= to { open.pop(); if last > at { out.push((at, last)) } };
    for (i, d) in lines.enumerate() {
        let Some(d) = d else { continue };
        close(&mut open, d, last);
        open.push((d, i));
        last = i;
    }
    close(&mut open, 0, last);
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Duration = Duration::from_secs(60);

    fn lines(lang: &str, text: &str) -> Lines {
        let t: Vec<&str> = text.split('\n').collect();
        let mut l = Lines::new(Grammar::load(lang).unwrap(), t.len());
        assert!(l.run(|i| t[i].to_string(), ALL));
        l
    }

    /// The words of `text` coloured `c`.
    fn words(lang: &str, text: &str, c: Class) -> Vec<String> {
        let l = lines(lang, text);
        text.split('\n').enumerate().flat_map(|(i, t)| {
            let mut at = 0;
            l.runs(i).iter().filter_map(|&(e, k)| { let w = &t[at..e as usize]; at = e as usize; (k == Some(c)).then(|| w.trim().to_string()) }).collect::<Vec<_>>()
        }).collect()
    }

    #[test]
    fn names() {
        for (n, g) in [("a.rs", "rust"), ("A.JSON", "json"), ("Makefile", "make"), ("CMakeLists.txt", "cmake"), ("Dockerfile", "docker"), ("a.d.ts", "typescript"), ("Cargo.lock", "toml")] { assert_eq!(language(n, ""), Some(g), "{n}"); }
        assert_eq!(language("run", "#!/usr/bin/env -S python3 -u"), Some("python"));
        assert_eq!(language("run", "#!/bin/bash -e"), Some("shellscript"));
        assert_eq!((language("a.txt", "x"), language("LICENSE", "")), (None, None));
    }

    /// Every grammar packed reads, and takes a line.
    #[test]
    fn every_grammar_loads() {
        fn sent<T: Send>(_: &T) {}
        for (n, ..) in GRAMMARS {
            let g = Grammar::load(n).unwrap_or_else(|| panic!("{n}"));
            sent(&g);
            assert!(Lines::new(g, 2).run(|_| "a = \"b\" // c # d <e f='g'>".into(), ALL), "{n}");
        }
    }

    #[test]
    fn classes() {
        let rs = "// c\nfn main() { let n: u8 = 3; println!(\"hi\"); }";
        assert_eq!(words("rust", rs, Class::Comment), ["// c"]);
        assert_eq!(words("rust", rs, Class::Number), ["3"]);
        assert_eq!(words("rust", rs, Class::String), ["\"hi\""]);
        assert!(words("rust", rs, Class::Keyword).contains(&"fn".to_string()) && words("rust", rs, Class::Title).contains(&"main".to_string()));
        assert_eq!(words("json", "{\"a\": \"b\", \"n\": 1, \"t\": true}", Class::String), ["\"b\""]);
        assert_eq!(words("yaml", "a: b\nc: 1", Class::Attr), ["a", "c"]);
        // what is inside `${}` is code, not string
        let ts = words("typescript", "const s = `a ${b.c} d`", Class::String).join("|");
        assert!(ts.contains("`a") && !ts.contains("b.c"), "{ts}");
    }

    /// An edit does again only what it changed, and comes out as the whole done afresh.
    #[test]
    fn an_edit_goes_as_far_as_it_changes() {
        let mut t: Vec<String> = (0..2000).map(|i| format!("let a{i} = \"x\"; // {i}")).collect();
        let mut l = Lines::new(Grammar::load("rust").unwrap(), t.len());
        l.run(|i| t[i].clone(), ALL);
        let edit = |t: &mut Vec<String>, l: &mut Lines, r: Range<usize>, new: &[&str]| {
            t.splice(r.clone(), new.iter().map(|s| s.to_string()));
            l.edit(r, new.len());
            let mut n = 0;
            assert!(l.run(|i| { n += 1; t[i].clone() }, ALL));
            let fresh = lines("rust", &t.join("\n"));
            for i in 0..t.len() { assert_eq!(l.runs(i), fresh.runs(i), "line {i}: {}", t[i]); }
            n
        };
        assert!(edit(&mut t, &mut l, 100..101, &["let b = 2;"]) <= 2);
        assert!(edit(&mut t, &mut l, 200..202, &["a", "b", "c", "d"]) <= 5);
        assert!(edit(&mut t, &mut l, 300..303, &[]) <= 2);
        // a comment opened runs to the end, and closed again gives the lines back
        assert!(edit(&mut t, &mut l, 1000..1001, &["/* open"]) > 900);
        assert!(edit(&mut t, &mut l, 1000..1001, &["/* open */"]) > 900);
    }

    #[test]
    fn stops_when_its_time_is_up() {
        let t = "fn f() { let x = 1; }".to_string();
        let mut l = Lines::new(Grammar::load("rust").unwrap(), 200_000);
        assert!(!l.run(|_| t.clone(), Duration::from_millis(5)));
        assert!(l.runs(0).len() > 3 && l.runs(199_999).is_empty());
    }

    #[test]
    fn folds_by_indent() {
        let d = |s: &str| folds(s.split('\n').map(|l| (!l.trim().is_empty()).then(|| (l.len() - l.trim_start().len()) as u32)));
        assert_eq!(d("fn a() {\n  x\n\n  if b {\n    c\n  }\n}\ny"), [(0, 5), (3, 4)]);
        assert_eq!(d("a\nb"), []);
    }
}
