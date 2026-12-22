//! `diagrams::render` as WebAssembly. Only numbers cross that boundary, so text goes
//! through memory: the page asks for [`source_buffer`], writes the source there in
//! UTF-8, calls [`render`], and reads the answer at [`answer`]. `site/renderer.mjs`
//! is the other side of this.

use std::cell::RefCell;

thread_local! {
    static SOURCE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ANSWER: RefCell<String> = const { RefCell::new(String::new()) };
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

/// Renders the source in the buffer.
#[unsafe(no_mangle)]
pub extern "C" fn render() -> Outcome {
    let drawn = SOURCE.with_borrow(|source| {
        let source = std::str::from_utf8(source).map_err(|e| e.to_string())?;
        diagrams::render(source).map_err(|e| e.to_string())
    });
    let (outcome, text) = match drawn {
        Ok(svg) => (Outcome::Svg, svg),
        Err(message) => (Outcome::Error, message),
    };
    ANSWER.set(text);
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
