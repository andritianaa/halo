//! Addresses by name, for the `hotpatch` development build alone: the root crate's code is replaced
//! while it runs, its statics with it; this crate's are not (`hotpatch::Kept` there).
use std::collections::HashMap;
use std::sync::Mutex;

static AT: Mutex<Option<HashMap<&'static str, usize>>> = Mutex::new(None);

#[inline(never)]
pub fn at(name: &str) -> Option<usize> { AT.lock().unwrap().as_ref()?.get(name).copied() }

/// `name` is copied: the caller's own goes with the code it is in.
#[inline(never)]
pub fn put(name: &str, at: usize) { AT.lock().unwrap().get_or_insert_default().insert(String::leak(name.to_string()), at); }
