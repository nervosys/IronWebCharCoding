//! EUC-JP (indexes jis0208 and jis0212).
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct EucJpDecoder;

impl EucJpDecoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl DecodeHandler for EucJpDecoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("EucJpDecoder")
    }
}

#[derive(Debug)]
pub(crate) struct EucJpEncoder;

impl EucJpEncoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl EncodeHandler for EucJpEncoder {
    fn handle(&mut self, _c: Option<char>, _out: &mut Vec<u8>) -> Encoded {
        todo!("EucJpEncoder")
    }
}
