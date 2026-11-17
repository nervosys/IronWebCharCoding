//! The replacement decoder: one U+FFFD for any non-empty input, then nothing.
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, Pushback};

#[derive(Debug)]
pub(crate) struct ReplacementDecoder;

impl ReplacementDecoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl DecodeHandler for ReplacementDecoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("ReplacementDecoder")
    }
}
