//! Live heap of a parsed Markdown file: cargo run --release -p fdl_core --example md_mem <file.md>
#[cfg(target_os = "macos")]
unsafe extern "C" { fn malloc_zone_statistics(zone: *const u8, stats: *mut [usize; 4]); }
#[cfg(target_os = "macos")]
fn live() -> f64 { let mut s = [0usize; 4]; unsafe { malloc_zone_statistics(std::ptr::null(), &mut s) }; s[1] as f64 / 1048576. }
#[cfg(not(target_os = "macos"))]
fn main() { eprintln!("macOS only: it reads malloc_zone_statistics") }
#[cfg(target_os = "macos")]
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let base = live();
    let text = std::fs::read_to_string(&path).unwrap();
    let t = live();
    let doc = fdl_core::markdown::parse_file(&text, "Big", None);
    let d = live();
    let (mut blocks, mut chars, mut spans) = (0usize, 0usize, 0usize);
    fn walk(b: &[fdl_core::model::Block], n: &mut usize, c: &mut usize, s: &mut usize) { for x in b { *n += 1; *c += x.text.text.len(); *s += x.text.runs.len(); walk(&x.children, n, c, s); } }
    walk(&doc.blocks, &mut blocks, &mut chars, &mut spans);
    println!("file {:.1} MiB text, parsed doc {:.1} MiB live ({:.1}x), {} blocks, {:.1} MiB block text, {} style runs, {:.0} B/block",
        t - base, d - t, (d - t) / (t - base), blocks, chars as f64 / 1048576., spans, (d - t) * 1048576. / blocks as f64);
    println!("size_of Block {} B, Run {} B, BlockKind {} B, RichText {} B", std::mem::size_of::<fdl_core::model::Block>(), std::mem::size_of::<fdl_core::model::Run>(), std::mem::size_of::<fdl_core::model::BlockKind>(), std::mem::size_of::<fdl_core::model::RichText>());
}
