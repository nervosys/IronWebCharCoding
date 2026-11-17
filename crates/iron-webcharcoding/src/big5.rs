//! Big5 (index Big5).
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct Big5Decoder;

impl Big5Decoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl DecodeHandler for Big5Decoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("Big5Decoder")
    }
}

#[derive(Debug)]
pub(crate) struct Big5Encoder;

impl Big5Encoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl EncodeHandler for Big5Encoder {
    fn handle(&mut self, _c: Option<char>, _out: &mut Vec<u8>) -> Encoded {
        todo!("Big5Encoder")
    }
}
