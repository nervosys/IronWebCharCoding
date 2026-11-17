//! x-user-defined: ASCII below 0x80; bytes 0x80..=0xFF map to U+F780..=U+F7FF.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct XUserDefinedDecoder;

impl DecodeHandler for XUserDefinedDecoder {
    fn handle(&mut self, byte: Option<u8>, _: &mut Pushback) -> Decoded {
        match byte {
            None => Decoded::Finished,
            Some(b @ 0x00..=0x7F) => Decoded::One(b as char),
            Some(b) => Decoded::One(
                char::from_u32(0xF780 + u32::from(b) - 0x80)
                    .expect("U+F780..=U+F7FF are scalar values"),
            ),
        }
    }
}

#[derive(Debug)]
pub(crate) struct XUserDefinedEncoder;

impl EncodeHandler for XUserDefinedEncoder {
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        match c {
            None => Encoded::Finished,
            Some(c) if c.is_ascii() => {
                out.push(c as u8);
                Encoded::Continue
            }
            Some(c @ '\u{F780}'..='\u{F7FF}') => {
                out.push((c as u32 - 0xF780 + 0x80) as u8);
                Encoded::Continue
            }
            Some(c) => Encoded::Error(c),
        }
    }
}
