//! The PDF worker process (`halo_pdf::worker`): a binary of its own for callers that would rather
//! not start themselves as the worker (`worker::main` says how). Its heap is capped
//! (`worker::Capped`).

// The app's: big blocks go back to the system when freed. Windows' own heap does that.
#[cfg(unix)]
#[path = "../../../../src/big_alloc.rs"]
mod big_alloc;

#[cfg(unix)]
#[global_allocator]
static ALLOC: halo_pdf::worker::Capped<big_alloc::Alloc> = halo_pdf::worker::Capped(big_alloc::Alloc);
#[cfg(windows)]
#[global_allocator]
static ALLOC: halo_pdf::worker::Capped = halo_pdf::worker::Capped(std::alloc::System);

#[cfg(target_family = "wasm")]
fn main() {}

#[cfg(not(target_family = "wasm"))]
fn main() {
    if std::env::args().nth(1).as_deref() != Some(halo_pdf::worker::ARG) {
        eprintln!("halo-pdf-worker: started by Halo notes to read PDF files; not meant to be run by hand");
        std::process::exit(2);
    }
    halo_pdf::worker::main(halo_pdf::Fonts::default());
}
