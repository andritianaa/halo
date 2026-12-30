//! Store memory on a library, without a window (macOS): phys_footprint after
//! `open_top_folder` and `list`, and the live malloc heap, which unlike the footprint does not
//! wander between runs. Used to rule the store in or out of a version's memory change
//! (docs/MEMORY.md, 大库内存): cargo run --release -p fdl_core --example store_mem <library>
#[cfg(target_os = "macos")]
use std::time::Instant;
#[cfg(target_os = "macos")]
unsafe extern "C" { fn proc_pid_rusage(pid: i32, flavor: i32, buf: *mut u64) -> i32; fn malloc_zone_statistics(zone: *const u8, stats: *mut [usize; 4]); }
#[cfg(target_os = "macos")]
fn live() -> f64 { let mut s = [0usize; 4]; unsafe { malloc_zone_statistics(std::ptr::null(), &mut s) }; s[1] as f64 / 1048576. }
#[cfg(target_os = "macos")]
fn fp() -> (f64, f64) { let mut b = [0u64; 64]; unsafe { proc_pid_rusage(std::process::id() as i32, 4, b.as_mut_ptr()); } (b[9] as f64 / 1048576., b[30] as f64 / 1048576.) }
#[cfg(not(target_os = "macos"))]
fn main() { eprintln!("macOS only: it reads malloc_zone_statistics") }
#[cfg(target_os = "macos")]
fn main() {
    let root = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    println!("start {:.1} MiB", fp().0);
    let t = Instant::now();
    let mut s = fdl_core::store::Store::open_top_folder(&root).unwrap();
    let a = fp(); println!("open {:.0} ms, {:.1} MiB (peak {:.1})", t.elapsed().as_secs_f64() * 1e3, a.0, a.1);
    let e = s.list();
    let a = fp(); println!("list {} entries, {:.1} MiB (peak {:.1}) live {:.1}", e.len(), a.0, a.1, live());
    drop(e);
    let a = fp(); println!("list dropped, {:.1} MiB live {:.1}", a.0, live());
}
