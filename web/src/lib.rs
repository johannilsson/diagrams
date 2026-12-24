//! `diagrams` as WebAssembly. Only numbers cross that boundary, so text goes
//! through memory: the page asks for [`source_buffer`], writes the source there in
//! UTF-8, calls [`render`], and reads the answer at [`answer`]. `site/renderer.mjs`
//! is the other side of this.

use diagrams::Scheme;
use std::cell::{Cell, RefCell};

thread_local! {
    static SOURCE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ANSWER: RefCell<String> = const { RefCell::new(String::new()) };
    static ERROR_LINE: Cell<Option<usize>> = const { Cell::new(None) };
}

/// What [`answer`] holds after a [`render`].
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// What is wrong with the source.
    Error = 0,
    /// The SVG.
    Svg = 1,
}

/// Where to write a source of `len` bytes, until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn source_buffer(len: usize) -> *mut u8 {
    SOURCE.with_borrow_mut(|source| {
        source.clear();
        source.resize(len, 0);
        source.as_mut_ptr()
    })
}

/// Renders the source in the buffer: in the light colours alone when `scheme` is 1, in the
/// dark when it is 2, or else as its theme has it.
#[unsafe(no_mangle)]
pub extern "C" fn render(scheme: u32) -> Outcome {
    let drawn = |diagram: diagrams::Diagram| match scheme {
        1 => diagram.render_in(Scheme::Light),
        2 => diagram.render_in(Scheme::Dark),
        _ => diagram.render(),
    };
    let (outcome, text, line) = SOURCE.with_borrow(|source| match std::str::from_utf8(source).map(diagrams::parse) {
        Ok(Ok(diagram)) => (Outcome::Svg, drawn(diagram), None),
        Ok(Err(e)) => (Outcome::Error, e.to_string(), e.location().map(|at| at.line)),
        Err(e) => (Outcome::Error, e.to_string(), None),
    });
    ANSWER.set(text);
    ERROR_LINE.set(line);
    outcome
}

/// Where the last [`render`]'s answer is, until the next one.
#[unsafe(no_mangle)]
pub extern "C" fn answer() -> *const u8 {
    ANSWER.with_borrow(|text| text.as_ptr())
}

/// How many bytes the answer is.
#[unsafe(no_mangle)]
pub extern "C" fn answer_len() -> usize {
    ANSWER.with_borrow(String::len)
}

/// The line the last [`render`]'s error is on, counted from 1; 0 when there is no error,
/// or it is about no one place.
#[unsafe(no_mangle)]
pub extern "C" fn error_line() -> usize {
    ERROR_LINE.get().unwrap_or(0)
}
