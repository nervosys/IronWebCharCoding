//! The machinery every encoding plugs into.
//!
//! The Encoding Standard defines each decoder and encoder as a *handler*: a
//! state machine fed one item at a time (a byte or a code point, or
//! end-of-queue) that answers with output, an error, "continue" or
//! "finished", and that may *prepend* items back onto its input. This module
//! is that model, plus the one driver that runs any handler over a buffer, so
//! that each encoding is written once, as the standard describes it, and the
//! buffering, streaming and error policy live in one place.

/// What a decoder handler produced for one byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decoded {
    /// Consumed; nothing to emit yet.
    Continue,
    /// One code point.
    One(char),
    /// Two code points (Big5 has four sequences that decode to a pair).
    Two(char, char),
    /// Malformed input. The handler has already reset itself and prepended
    /// whatever bytes must be read again.
    Error,
    /// End-of-queue reached with no pending state.
    Finished,
}

/// Bytes a handler has put back in front of the input.
///
/// The standard's decoders prepend at most three bytes (gb18030's four-byte
/// path), so a fixed array suffices and nothing allocates.
#[derive(Debug, Default, Clone)]
pub(crate) struct Pushback {
    /// Stored in reverse: the next byte to read is at `len - 1`.
    stack: [u8; 4],
    len: usize,
}

impl Pushback {
    /// Put `bytes` back so that they are read next, in the order given.
    pub(crate) fn prepend(&mut self, bytes: &[u8]) {
        for &b in bytes.iter().rev() {
            assert!(
                self.len < self.stack.len(),
                "a handler prepended more than four bytes"
            );
            self.stack[self.len] = b;
            self.len += 1;
        }
    }

    fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            Some(self.stack[self.len])
        }
    }
}

/// A decoder, as the standard defines one.
pub(crate) trait DecodeHandler: Send + Sync {
    /// Handle `byte`, or end-of-queue when `None`.
    ///
    /// At end-of-queue a handler with pending state returns `Error` (and
    /// clears the state); a handler with none returns `Finished`. The driver
    /// keeps calling with `None` until it sees `Finished`.
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded;
}

/// What an encoder handler did with one code point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoded {
    /// Bytes, if any, were written to the output.
    Continue,
    /// The code point has no representation in this encoding.
    Error(char),
    /// End-of-queue handled; any closing bytes were written.
    Finished,
}

/// An encoder, as the standard defines one.
pub(crate) trait EncodeHandler: Send + Sync {
    /// Handle `c`, or end-of-queue when `None`, appending bytes to `out`.
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded;
}

/// How the driver treats a decoding error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnError {
    /// Emit U+FFFD and go on (the standard's "replacement" mode).
    Replace,
    /// Stop at the first error (the standard's "fatal" mode).
    Stop,
}

/// What a decoding run ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DecodeRun {
    /// Bytes of `src` consumed.
    pub read: usize,
    /// At least one error was replaced, or (with `OnError::Stop`) one stopped
    /// the run.
    pub had_errors: bool,
    /// Whether end-of-queue was fully processed.
    pub finished: bool,
}

/// Run `handler` over `src`, appending text to `dst`.
///
/// With `last` false the run stops when `src` is exhausted, leaving the
/// handler's state (and any pushed-back bytes) for the next call; with `last`
/// true it then processes end-of-queue.
pub(crate) fn decode_run(
    handler: &mut dyn DecodeHandler,
    pushback: &mut Pushback,
    src: &[u8],
    last: bool,
    dst: &mut String,
    on_error: OnError,
) -> DecodeRun {
    let mut pos = 0;
    let mut had_errors = false;
    loop {
        let byte = if let Some(b) = pushback.pop() {
            Some(b)
        } else if pos < src.len() {
            pos += 1;
            Some(src[pos - 1])
        } else if last {
            None
        } else {
            return DecodeRun {
                read: pos,
                had_errors,
                finished: false,
            };
        };
        match handler.handle(byte, pushback) {
            Decoded::Continue => {}
            Decoded::One(c) => dst.push(c),
            Decoded::Two(a, b) => {
                dst.push(a);
                dst.push(b);
            }
            Decoded::Error => {
                had_errors = true;
                match on_error {
                    OnError::Replace => dst.push('\u{FFFD}'),
                    OnError::Stop => {
                        return DecodeRun {
                            read: pos,
                            had_errors,
                            finished: false,
                        };
                    }
                }
            }
            Decoded::Finished => {
                return DecodeRun {
                    read: pos,
                    had_errors,
                    finished: true,
                };
            }
        }
    }
}

/// How the driver treats an unmappable code point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnUnmappable {
    /// Write it as an HTML decimal numeric character reference, `&#NNNN;`,
    /// fed back through the encoder (the standard's "html" error mode).
    Html,
    /// Stop at it (the standard's "fatal" error mode).
    Stop,
}

/// What an encoding run ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EncodeRun {
    /// Bytes of `src` (UTF-8) consumed.
    pub read: usize,
    /// The first unmappable code point, if any.
    pub unmappable: Option<char>,
}

/// Run `handler` over `src`, appending bytes to `dst`.
pub(crate) fn encode_run(
    handler: &mut dyn EncodeHandler,
    src: &str,
    last: bool,
    dst: &mut Vec<u8>,
    on_unmappable: OnUnmappable,
) -> EncodeRun {
    let mut first_unmappable = None;
    for (offset, c) in src.char_indices() {
        if let Encoded::Error(bad) = handler.handle(Some(c), dst) {
            first_unmappable.get_or_insert(bad);
            match on_unmappable {
                OnUnmappable::Stop => {
                    return EncodeRun {
                        read: offset + c.len_utf8(),
                        unmappable: Some(bad),
                    };
                }
                OnUnmappable::Html => {
                    // The reference is ASCII, which every encoder with an
                    // error case can represent, so this cannot recurse.
                    let reference = format!("&#{};", bad as u32);
                    for r in reference.chars() {
                        let again = handler.handle(Some(r), dst);
                        debug_assert_eq!(again, Encoded::Continue);
                    }
                }
            }
        }
    }
    if last {
        let end = handler.handle(None, dst);
        debug_assert_eq!(end, Encoded::Finished);
    }
    EncodeRun {
        read: src.len(),
        unmappable: first_unmappable,
    }
}
