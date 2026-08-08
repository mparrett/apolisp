//! The browser boundary: a zero-import wasm entry point over `session::Session`.
//!
//! Unlike its three neighbours this adapter installs **no primitives** — it adds
//! no capability and decides nothing about what a program means. It is a
//! *driver*, the sibling of `src/main.rs` for a host that has no stdin. It lives
//! here because ADR-045's test is "is this host boundary or language?", and a
//! pointer-and-length ABI is entirely the former; `adapters::install` does not
//! call it, and nothing in `lib.rs` depends on it.
//!
//! **Zero imports, and that is load-bearing rather than a flourish.** The module
//! is built with `--no-default-features`, so `fs`, `tcp`, `term` and `json` are
//! all cut — which is ADR-013's subtraction harness pointed at a real host
//! rather than at a test. The resulting module imports nothing, so BUILD.md rule
//! 5 holds by construction: code that cannot call the host cannot reach a clock
//! or an entropy source, whatever it is asked to evaluate.
//!
//! Output arrives the way ADR-029 already routes it — `vm.emit` into a buffer,
//! drained per input by `take_output` — so there is no second live output path
//! here and nothing to keep in step with Q33's terminal problem.
//!
//! ## The ABI
//!
//! Three exports, and the caller owns the sequencing:
//!
//! ```text
//! alloc(n)        -> ptr      reserve n bytes for the input
//! eval(ptr, len)  -> out_len  evaluate the UTF-8 at ptr; answer the reply length
//! out_ptr()       -> ptr      where that reply starts
//! ```
//!
//! `out_ptr` is only valid until the next `eval`, which is the same contract
//! `take_output` has and the reason the reply length comes back from `eval`
//! rather than from a fourth export.

use crate::printer;
use crate::session::{Ended, Session};
use std::cell::RefCell;

thread_local! {
    /// One session for the life of the page, so a function defined in one input
    /// is callable from the next — the milestone 9 property, unchanged by the
    /// host it is driven from (ADR-044 parts 2 and 3).
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Reserve `n` bytes the caller can write input into.
///
/// Deliberately leaks: the buffer's lifetime belongs to the JS side, which
/// writes into it and then hands the pointer straight back to `eval`. A page
/// that evaluates a few thousand forms leaks a few thousand short strings, which
/// is cheaper than an ABI with a matching `free` that a caller can get wrong.
///
/// # Safety
/// The returned pointer is valid for `n` bytes and is never reclaimed.
#[no_mangle]
pub extern "C" fn alloc(n: usize) -> *mut u8 {
    let mut buf: Vec<u8> = Vec::with_capacity(n);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Evaluate one input and answer the length of the reply.
///
/// The reply is the transcript the terminal REPL prints: emitted output first,
/// then the value — or the `--- threw` section, using the same headings a `.out`
/// golden uses, minus the exit status, because there is no exit.
///
/// A read error is rendered against `<repl>` for the same reason `main.rs` does
/// it: the position is real and points into the line just typed.
///
/// # Safety
/// `ptr` must point at `len` bytes of valid UTF-8, as returned by `alloc`.
#[no_mangle]
pub unsafe extern "C" fn eval(ptr: *const u8, len: usize) -> usize {
    let src = match std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) {
        Ok(s) => s,
        // Not a panic: `panic = "abort"` in a wasm build takes the page with it,
        // and malformed input from the host is not a reason to lose the session.
        Err(e) => return store(&format!("apolisp: input is not valid UTF-8: {e}")),
    };
    SESSION.with(|cell| {
        let mut slot = cell.borrow_mut();
        let session = slot.get_or_insert_with(Session::new);
        let text = match session.eval(src) {
            Ok(ended) => {
                let mut text = session.take_output();
                match ended {
                    Ended::Value(v) => {
                        text.push_str(&printer::print(&v, &session.vm.interner));
                    }
                    Ended::Threw(unwind) => {
                        text.push_str("--- threw\n");
                        text.push_str(&printer::print(&unwind.value, &session.vm.interner));
                        for v in &unwind.suppressed {
                            text.push_str("\n--- suppressed\n");
                            text.push_str(&printer::print(v, &session.vm.interner));
                        }
                    }
                }
                text
            }
            Err(e) => e.render("<repl>", src),
        };
        store(&text)
    })
}

/// Where the last reply starts. Valid until the next `eval`.
#[no_mangle]
pub extern "C" fn out_ptr() -> *const u8 {
    OUT.with(|cell| cell.borrow().as_ptr())
}

/// True when the input stopped *mid-form* and the page should keep taking lines.
///
/// Exported because the alternative is the page re-implementing the reader's
/// idea of "unfinished", and two answers to that question is how a prompt starts
/// hanging on a typo (ADR-044 part 5).
///
/// # Safety
/// `ptr` must point at `len` bytes of valid UTF-8, as returned by `alloc`.
#[no_mangle]
pub unsafe extern "C" fn wants_more(ptr: *const u8, len: usize) -> u32 {
    match std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) {
        Ok(s) => u32::from(crate::session::wants_more(s)),
        Err(_) => 0,
    }
}

fn store(text: &str) -> usize {
    OUT.with(|cell| {
        let mut out = cell.borrow_mut();
        *out = text.as_bytes().to_vec();
        out.len()
    })
}
