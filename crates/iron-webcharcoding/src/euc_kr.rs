//! EUC-KR (index EUC-KR, as Windows code page 949).
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct EucKrDecoder;

impl EucKrDecoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl DecodeHandler for EucKrDecoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("EucKrDecoder")
    }
}

#[derive(Debug)]
pub(crate) struct EucKrEncoder;

impl EucKrEncoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl EncodeHandler for EucKrEncoder {
    fn handle(&mut self, _c: Option<char>, _out: &mut Vec<u8>) -> Encoded {
        todo!("EucKrEncoder")
    }
}
