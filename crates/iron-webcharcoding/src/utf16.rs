//! UTF-16BE and UTF-16LE decoders. There are no UTF-16 encoders: the standard
//! encodes UTF-16 requests as UTF-8.

use crate::handler::{DecodeHandler, Decoded, Pushback};

#[derive(Debug)]
pub(crate) struct Utf16Decoder {
    big_endian: bool,
    lead_byte: Option<u8>,
    lead_surrogate: Option<u16>,
}

impl Utf16Decoder {
    pub(crate) fn new(big_endian: bool) -> Self {
        Self {
            big_endian,
            lead_byte: None,
            lead_surrogate: None,
        }
    }
}

impl DecodeHandler for Utf16Decoder {
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded {
        let Some(byte) = byte else {
            if self.lead_byte.is_some() || self.lead_surrogate.is_some() {
                self.lead_byte = None;
                self.lead_surrogate = None;
                return Decoded::Error;
            }
            return Decoded::Finished;
        };
        let Some(first) = self.lead_byte.take() else {
            self.lead_byte = Some(byte);
            return Decoded::Continue;
        };
        let unit = if self.big_endian {
            u16::from_be_bytes([first, byte])
        } else {
            u16::from_le_bytes([first, byte])
        };
        if let Some(lead) = self.lead_surrogate.take() {
            if (0xDC00..=0xDFFF).contains(&unit) {
                let c = 0x10000 + ((u32::from(lead) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
                return Decoded::One(
                    char::from_u32(c).expect("a surrogate pair is a scalar value"),
                );
            }
            // Read this unit again, as the start of whatever follows.
            pushback.prepend(&[first, byte]);
            return Decoded::Error;
        }
        match unit {
            0xD800..=0xDBFF => {
                self.lead_surrogate = Some(unit);
                Decoded::Continue
            }
            0xDC00..=0xDFFF => Decoded::Error,
            _ => Decoded::One(char::from_u32(u32::from(unit)).expect("non-surrogate unit")),
        }
    }
}
