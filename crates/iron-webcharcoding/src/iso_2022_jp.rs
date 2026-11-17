//! ISO-2022-JP (index jis0208, plus the standard's katakana mapping).
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct Iso2022JpDecoder;

impl Iso2022JpDecoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl DecodeHandler for Iso2022JpDecoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("Iso2022JpDecoder")
    }
}

#[derive(Debug)]
pub(crate) struct Iso2022JpEncoder;

impl Iso2022JpEncoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl EncodeHandler for Iso2022JpEncoder {
    fn handle(&mut self, _c: Option<char>, _out: &mut Vec<u8>) -> Encoded {
        todo!("Iso2022JpEncoder")
    }
}
