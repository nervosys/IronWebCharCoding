//! Shift_JIS (index jis0208, as Windows code page 932).
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct ShiftJisDecoder;

impl ShiftJisDecoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl DecodeHandler for ShiftJisDecoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("ShiftJisDecoder")
    }
}

#[derive(Debug)]
pub(crate) struct ShiftJisEncoder;

impl ShiftJisEncoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl EncodeHandler for ShiftJisEncoder {
    fn handle(&mut self, _c: Option<char>, _out: &mut Vec<u8>) -> Encoded {
        todo!("ShiftJisEncoder")
    }
}
