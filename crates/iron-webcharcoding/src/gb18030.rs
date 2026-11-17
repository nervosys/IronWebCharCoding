//! gb18030 and GBK (index gb18030 and index gb18030 ranges).
//!
//! STUB: to be implemented from the Encoding Standard.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct Gb18030Decoder;

impl Gb18030Decoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl DecodeHandler for Gb18030Decoder {
    fn handle(&mut self, _byte: Option<u8>, _pushback: &mut Pushback) -> Decoded {
        todo!("Gb18030Decoder")
    }
}

#[derive(Debug)]
pub(crate) struct Gb18030Encoder;

impl Gb18030Encoder {
    pub(crate) fn new(gbk: bool) -> Self {
        let _ = gbk;
        Self
    }
}

impl EncodeHandler for Gb18030Encoder {
    fn handle(&mut self, _c: Option<char>, _out: &mut Vec<u8>) -> Encoded {
        todo!("Gb18030Encoder")
    }
}
