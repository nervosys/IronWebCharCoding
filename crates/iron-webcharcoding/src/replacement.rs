//! The replacement decoder: one U+FFFD for any non-empty input, then nothing.

use crate::handler::{DecodeHandler, Decoded, Pushback};

#[derive(Debug)]
pub(crate) struct ReplacementDecoder {
    error_returned: bool,
}

impl ReplacementDecoder {
    pub(crate) fn new() -> Self {
        Self {
            error_returned: false,
        }
    }
}

impl DecodeHandler for ReplacementDecoder {
    fn handle(&mut self, byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        if byte.is_none() || self.error_returned {
            return Decoded::Finished;
        }
        self.error_returned = true;
        Decoded::Error
    }
}
