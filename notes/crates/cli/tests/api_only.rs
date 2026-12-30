//! The command line, and the web build's sync beside it, reach the core only through its door,
//! `fdl_core::api` (docs/ARCHITECTURE.md).

#[test]
fn the_cli_and_web_sync_use_only_the_core_api() {
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests/api_only.rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                for (i, line) in text.lines().enumerate() {
                    let mut rest = line;
                    while let Some(at) = rest.find("fdl_core::") {
                        rest = &rest[at + "fdl_core::".len()..];
                        if !rest.starts_with("api::") { out.push(format!("{}:{}: {}", p.display(), i + 1, line.trim())) }
                    }
                }
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut past = vec![];
    for d in ["src", "tests", "../web-sync/src"] { walk(&root.join(d), &mut past) }
    assert!(past.is_empty(), "past fdl_core::api:\n{}", past.join("\n"));
}

/// The door lists what it lets through, item by item: no file of `fdl_core::api` hands on a module
/// of the core whole (`pub use crate::store;`, `crate::{remote, …}`, `crate::board::actions`) or all
/// of one (`::*`). A module is one with a file or folder of its own under `crates/core/src`.
#[test]
fn the_core_api_names_each_item_it_lets_through() {
    let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/src");
    // names compared exactly: macOS's file system would take `Gh` for `gh.rs`
    let module = |path: &[&str]| {
        let Some((name, up)) = path.split_last() else { return false };
        let dir = up.iter().fold(core.clone(), |d, p| d.join(p));
        std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| e.file_name().to_str().is_some_and(|f| f == *name || f.strip_suffix(".rs") == Some(*name)))
    };
    let mut whole = vec![];
    for e in std::fs::read_dir(core.join("api")).unwrap().flatten() {
        let text = std::fs::read_to_string(e.path()).unwrap();
        for (i, line) in text.lines().enumerate() {
            let Some(at) = line.find("pub use crate::") else { continue };
            let used = line[at + "pub use crate::".len()..].split(';').next().unwrap_or("");
            let (base, last) = match used.find('{') { Some(b) => (&used[..b], &used[b..]), None => used.rsplit_once("::").map_or(("", used), |(b, l)| (b, l)) };
            let base: Vec<&str> = base.split("::").filter(|p| !p.is_empty()).collect();
            let names: Vec<&str> = last.trim_matches(['{', '}']).split(',').map(|n| n.split(" as ").next().unwrap_or("").trim()).filter(|n| !n.is_empty()).collect();
            if used.contains('*') || names.iter().any(|n| *n == "self" || module(&[base.as_slice(), &[*n]].concat())) {
                whole.push(format!("{}:{}: {}", e.path().display(), i + 1, line.trim()))
            }
        }
    }
    assert!(whole.is_empty(), "modules handed on whole by fdl_core::api (name their items instead):\n{}", whole.join("\n"));
}
