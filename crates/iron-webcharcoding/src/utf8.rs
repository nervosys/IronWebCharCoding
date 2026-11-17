//! UTF-8, as the Encoding Standard decodes it.
//!
//! The decoder is the standard's: one error per maximal invalid prefix, with
//! the bounds on the second byte rejecting overlong forms, surrogates and code
//! points past U+10FFFF *at that byte*, so that the byte that broke a sequence
//! is read again as the possible start of the next one. That is what makes the
//! number of U+FFFD characters identical across conforming implementations.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};

#[derive(Debug)]
pub(crate) struct Utf8Decoder {
    code_point: u32,
    bytes_seen: u8,
    bytes_needed: u8,
    lower: u8,
    upper: u8,
}

impl Utf8Decoder {
    pub(crate) fn new() -> Self {
        Self {
            code_point: 0,
            bytes_seen: 0,
            bytes_needed: 0,
            lower: 0x80,
            upper: 0xBF,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }
}

impl DecodeHandler for Utf8Decoder {
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded {
        let Some(byte) = byte else {
            if self.bytes_needed != 0 {
                self.reset();
                return Decoded::Error;
            }
            return Decoded::Finished;
        };
        if self.bytes_needed == 0 {
            match byte {
                0x00..=0x7F => return Decoded::One(byte as char),
                0xC2..=0xDF => {
                    self.bytes_needed = 1;
                    self.code_point = u32::from(byte & 0x1F);
                }
                0xE0..=0xEF => {
                    if byte == 0xE0 {
                        self.lower = 0xA0;
                    }
                    if byte == 0xED {
                        self.upper = 0x9F;
                    }
                    self.bytes_needed = 2;
                    self.code_point = u32::from(byte & 0x0F);
                }
                0xF0..=0xF4 => {
                    if byte == 0xF0 {
                        self.lower = 0x90;
                    }
                    if byte == 0xF4 {
                        self.upper = 0x8F;
                    }
                    self.bytes_needed = 3;
                    self.code_point = u32::from(byte & 0x07);
                }
                _ => return Decoded::Error,
            }
            return Decoded::Continue;
        }
        if !(self.lower..=self.upper).contains(&byte) {
            self.reset();
            pushback.prepend(&[byte]);
            return Decoded::Error;
        }
        self.lower = 0x80;
        self.upper = 0xBF;
        self.code_point = (self.code_point << 6) | u32::from(byte & 0x3F);
        self.bytes_seen += 1;
        if self.bytes_seen != self.bytes_needed {
            return Decoded::Continue;
        }
        let c = self.code_point;
        self.reset();
        // The bounds above admit only scalar values.
        Decoded::One(char::from_u32(c).expect("bounded UTF-8 decodes to a scalar value"))
    }
}

/// The UTF-8 encoder. Every scalar value is representable.
#[derive(Debug)]
pub(crate) struct Utf8Encoder;

impl EncodeHandler for Utf8Encoder {
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        match c {
            None => Encoded::Finished,
            Some(c) => {
                let mut buf = [0; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                Encoded::Continue
            }
        }
    }
}
