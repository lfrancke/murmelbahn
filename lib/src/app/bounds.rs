//! Bounds on the lists in a course file, checked before they are read.
//!
//! The parser reserves memory for a list from its stored length and descends
//! one call deeper per stacked tile. Without bounds a file of a few bytes can
//! ask for gigabytes, or overflow the stack, and both abort the process.

use std::cell::Cell;

/// Deepest stack of tiles standing on each other. Real courses stay far
/// below it.
pub(crate) const MAX_TREE_DEPTH: u32 = 200;

thread_local! {
    /// Bytes of the course this thread is reading, unbounded outside
    /// [`reading`].
    static INPUT_LEN: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// Runs `read` with the length of the input it reads known to [`fits`].
pub(crate) fn reading<T>(input: &[u8], read: impl FnOnce() -> T) -> T {
    INPUT_LEN.set(input.len());
    let result = read();
    INPUT_LEN.set(usize::MAX);
    result
}

/// Whether a list of `count` elements of at least `min_bytes` each can be in
/// the input at all.
pub(crate) fn fits(count: impl Into<i64>, min_bytes: i64) -> bool {
    let count = count.into();
    count >= 0
        && count
            .checked_mul(min_bytes)
            .is_some_and(|n| usize::try_from(n).is_ok_and(|n| n <= INPUT_LEN.get()))
}
