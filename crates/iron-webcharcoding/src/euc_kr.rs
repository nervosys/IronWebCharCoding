//! EUC-KR (index EUC-KR, as Windows code page 949).

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};
use crate::index::{Reverse, code_point};
use crate::tables::euc_kr::EUC_KR;

#[derive(Debug)]
pub(crate) struct EucKrDecoder {
    lead: u8,
}

impl EucKrDecoder {
    pub(crate) fn new() -> Self {
        Self { lead: 0 }
    }
}

impl DecodeHandler for EucKrDecoder {
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded {
        let Some(byte) = byte else {
            if self.lead != 0 {
                self.lead = 0;
                return Decoded::Error;
            }
            return Decoded::Finished;
        };
        if self.lead != 0 {
            let lead = self.lead;
            self.lead = 0;
            if (0x41..=0xFE).contains(&byte) {
                let pointer = (usize::from(lead) - 0x81) * 190 + (usize::from(byte) - 0x41);
                if let Some(c) = code_point(&EUC_KR, pointer) {
                    return Decoded::One(c);
                }
            }
            if byte.is_ascii() {
                pushback.prepend(&[byte]);
            }
            return Decoded::Error;
        }
        match byte {
            0x00..=0x7F => Decoded::One(byte as char),
            0x81..=0xFE => {
                self.lead = byte;
                Decoded::Continue
            }
            _ => Decoded::Error,
        }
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
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        static R: Reverse = Reverse::new();
        let Some(c) = c else {
            return Encoded::Finished;
        };
        if c.is_ascii() {
            out.push(c as u8);
            return Encoded::Continue;
        }
        match R.first(&EUC_KR, c) {
            Some(p) => {
                out.push((p / 190 + 0x81) as u8);
                out.push((p % 190 + 0x41) as u8);
                Encoded::Continue
            }
            None => Encoded::Error(c),
        }
    }
}
