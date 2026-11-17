//! UTF-16BE and UTF-16LE decoders. There are no UTF-16 encoders: the standard encodes UTF-16 requests as UTF-8.
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, Pushback};

#[derive(Debug)]
pub(crate) struct Utf16Decoder;

impl Utf16Decoder {
    pub(crate) fn new(big_endian: bool) -> Self {
        let _ = big_endian;
        Self
    }
}

impl DecodeHandler for Utf16Decoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("Utf16Decoder")
    }
}
