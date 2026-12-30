//! Packs grammars/*.json (deflated, inflated when a language is first opened) and writes the tables of languages.txt
//! and grammars/deps.txt.

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=languages.txt");
    println!("cargo:rerun-if-changed=grammars");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let (mut code, mut have) = (String::from("static GRAMMARS: &[(&str, &[&str], &[u8])] = &[\n"), vec![]);
    for l in read("grammars/deps.txt").lines() {
        let mut w = l.split(' ');
        let name = w.next().unwrap();
        let json = std::fs::read(format!("grammars/{name}.json")).unwrap();
        std::fs::write(out.join(format!("{name}.z")), miniz_oxide::deflate::compress_to_vec(&json, 9)).unwrap();
        writeln!(code, "({name:?}, &{:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}.z\"))),", w.collect::<Vec<_>>()).unwrap();
        have.push(name.to_string());
    }
    code.push_str("];\nstatic NAMES: &[(&str, &str)] = &[\n");
    for l in read("languages.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut w = l.split(' ');
        let name = w.next().unwrap();
        // one left out for its licence: its files open uncoloured
        if have.iter().any(|h| h == name) { for n in w { writeln!(code, "({n:?}, {name:?}),").unwrap(); } }
    }
    code.push_str("];\n");
    std::fs::write(out.join("tables.rs"), code).unwrap();
}
