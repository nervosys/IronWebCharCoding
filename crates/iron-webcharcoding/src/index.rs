//! Lookups over the generated index tables, both directions.
//!
//! Decoding goes pointer -> code point, a direct array read. Encoding goes the
//! other way; the standard's "index pointer" is the *first* pointer for a code
//! point (Big5 sometimes wants the last), so each table gets a reverse map,
//! built on first use and then shared, rather than a scan per character.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The code point at `pointer` in a `u16` index, if any.
pub(crate) fn code_point(table: &[u16], pointer: usize) -> Option<char> {
    match table.get(pointer).copied() {
        None | Some(0) => None,
        Some(cp) => char::from_u32(u32::from(cp)),
    }
}

/// The code point at `pointer` in a `u32` index, if any.
pub(crate) fn code_point32(table: &[u32], pointer: usize) -> Option<char> {
    match table.get(pointer).copied() {
        None | Some(0) => None,
        Some(cp) => char::from_u32(cp),
    }
}

/// A lazily built code point -> pointer map over one index.
pub(crate) struct Reverse {
    first: OnceLock<HashMap<u32, usize>>,
    last: OnceLock<HashMap<u32, usize>>,
}

impl Reverse {
    pub(crate) const fn new() -> Self {
        Self { first: OnceLock::new(), last: OnceLock::new() }
    }

    /// The first pointer whose code point is `c`, in a `u16` table.
    pub(crate) fn first(&self, table: &[u16], c: char) -> Option<usize> {
        self.first
            .get_or_init(|| build(table.iter().map(|&v| u32::from(v)), true))
            .get(&(c as u32))
            .copied()
    }

    /// The last pointer whose code point is `c`, in a `u16` table.
    pub(crate) fn last(&self, table: &[u16], c: char) -> Option<usize> {
        self.last
            .get_or_init(|| build(table.iter().map(|&v| u32::from(v)), false))
            .get(&(c as u32))
            .copied()
    }

    /// The first pointer whose code point is `c`, in a `u32` table.
    pub(crate) fn first32(&self, table: &[u32], c: char) -> Option<usize> {
        self.first
            .get_or_init(|| build(table.iter().copied(), true))
            .get(&(c as u32))
            .copied()
    }
}

fn build(values: impl Iterator<Item = u32>, keep_first: bool) -> HashMap<u32, usize> {
    let mut map = HashMap::new();
    for (pointer, cp) in values.enumerate() {
        if cp == 0 {
            continue;
        }
        if keep_first {
            map.entry(cp).or_insert(pointer);
        } else {
            map.insert(cp, pointer);
        }
    }
    map
}
