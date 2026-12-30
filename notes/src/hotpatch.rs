//! `--features hotpatch` (macOS, run by `scripts/hot.sh` under `dx serve --hotpatch`): code changed in this
//! crate is patched into the running app without a restart (Dioxus's subsecond). A patch takes effect where
//! `call` is crossed: the window's and the editor's `render`, so a change under either shows on the next frame,
//! which `watch` asks for. Changing a struct's fields, `crates/core` or `vendor/` still needs a restart.
//! Without the feature `call` is the closure itself.
#[cfg(feature = "hotpatch")]
static PATCHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Connects to `dx serve`'s devtools socket (its address comes in the environment `dx` starts us with).
#[cfg(not(target_family = "wasm"))]
pub fn start() {
    #[cfg(feature = "hotpatch")]
    {
        dioxus_devtools::connect_subsecond();
        subsecond::register_handler(std::sync::Arc::new(|| { PATCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }));
    }
}

/// Draws every window again after a patch lands.
#[cfg(not(target_family = "wasm"))]
pub fn watch(_cx: &mut gpui::App) {
    #[cfg(feature = "hotpatch")]
    _cx.spawn(async move |cx| {
        let mut seen = 0;
        loop {
            cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
            let now = PATCHES.load(std::sync::atomic::Ordering::Relaxed);
            if now != seen { seen = now; cx.update(|cx| cx.refresh_windows()); }
        }
    }).detach();
}

/// Runs `f` through subsecond's jump table: the newest patched version of it and of what it calls.
#[inline(always)]
pub fn call<R>(f: impl FnMut() -> R) -> R {
    #[cfg(feature = "hotpatch")]
    { subsecond::call(f) }
    #[cfg(not(feature = "hotpatch"))]
    { let mut f = f; f() }
}

/// Stands in for a thread local whose value has to outlive a patch: a patch brings its own copy of
/// this crate's thread locals and statics, starting over, so the value is held by `fdl_core`, which
/// is never patched, under a name. For the main thread alone.
#[cfg(feature = "hotpatch")]
pub struct Kept<T>(&'static str, fn() -> T);
#[cfg(feature = "hotpatch")]
impl<T: 'static> Kept<T> {
    pub const fn new(name: &'static str, init: fn() -> T) -> Self { Self(name, init) }
    pub fn with<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        assert_eq!(std::thread::current().name(), Some("main"), "a Kept value is the main thread's");
        let at = fdl_core::kept::at(self.0).unwrap_or_else(|| {
            let at = Box::into_raw(Box::new((self.1)())) as usize;
            fdl_core::kept::put(self.0, at);
            at
        });
        // SAFETY: a leaked box of this name's type (a changed type needs a restart), on its one thread.
        f(unsafe { &*(at as *const T) })
    }
}
