//! The single-byte encodings: ASCII below 0x80, a 128-entry index above.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

/// The upper half of a single-byte encoding; `0` marks an unmapped byte.
pub(crate) type Index = [u16; 128];

#[derive(Debug)]
pub(crate) struct SingleByteDecoder {
    pub(crate) index: &'static Index,
}

impl DecodeHandler for SingleByteDecoder {
    fn handle(&mut self, byte: Option<u8>, _: &mut Pushback) -> Decoded {
        match byte {
            None => Decoded::Finished,
            Some(b @ 0x00..=0x7F) => Decoded::One(b as char),
            Some(b) => match self.index[usize::from(b - 0x80)] {
                0 => Decoded::Error,
                cp => Decoded::One(char::from_u32(u32::from(cp)).unwrap_or('\u{FFFD}')),
            },
        }
    }
}

#[derive(Debug)]
pub(crate) struct SingleByteEncoder {
    pub(crate) index: &'static Index,
}

impl EncodeHandler for SingleByteEncoder {
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        let Some(c) = c else {
            return Encoded::Finished;
        };
        if c.is_ascii() {
            out.push(c as u8);
            return Encoded::Continue;
        }
        let cp = c as u32;
        // 128 entries: a scan is as fast as anything smarter, and allocates
        // nothing.
        match self
            .index
            .iter()
            .position(|&v| v != 0 && u32::from(v) == cp)
        {
            Some(pointer) => {
                out.push(0x80 + pointer as u8);
                Encoded::Continue
            }
            None => Encoded::Error(c),
        }
    }
}
