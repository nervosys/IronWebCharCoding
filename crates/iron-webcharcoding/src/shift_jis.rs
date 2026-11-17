//! Shift_JIS (index jis0208, as Windows code page 932).
//!
//! Follows the Encoding Standard's Shift_JIS decoder and encoder. The
//! mappings come from the generated `JIS0208` table.

use std::sync::OnceLock;

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};
use crate::index::{Reverse, code_point};
use crate::tables::jis0208::JIS0208;

#[derive(Debug)]
pub(crate) struct ShiftJisDecoder {
    lead: u8,
}

impl ShiftJisDecoder {
    pub(crate) fn new() -> Self {
        Self { lead: 0 }
    }
}

impl DecodeHandler for ShiftJisDecoder {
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
            let offset = if byte < 0x7F { 0x40 } else { 0x41 };
            let lead_offset = if lead < 0xA0 { 0x81 } else { 0xC1 };
            if matches!(byte, 0x40..=0x7E | 0x80..=0xFC) {
                let pointer = (usize::from(lead) - lead_offset) * 188 + usize::from(byte) - offset;
                // The end-user-defined range, carried over from Windows.
                if (8836..=10715).contains(&pointer) {
                    let cp = 0xE000 - 8836 + pointer as u32;
                    return Decoded::One(char::from_u32(cp).expect("private use area"));
                }
                if let Some(c) = code_point(&JIS0208, pointer) {
                    return Decoded::One(c);
                }
            }
            if byte.is_ascii() {
                pushback.prepend(&[byte]);
            }
            return Decoded::Error;
        }
        match byte {
            0x00..=0x80 => Decoded::One(char::from(byte)),
            0xA1..=0xDF => {
                Decoded::One(char::from_u32(0xFF61 - 0xA1 + u32::from(byte)).expect("katakana"))
            }
            0x81..=0x9F | 0xE0..=0xFC => {
                self.lead = byte;
                Decoded::Continue
            }
            _ => Decoded::Error,
        }
    }
}

/// "index Shift_JIS pointer": jis0208 with pointers 8272..=8835 excluded.
fn shift_jis_pointer(c: char) -> Option<usize> {
    static TABLE: OnceLock<Vec<u16>> = OnceLock::new();
    static R: Reverse = Reverse::new();
    let table = TABLE.get_or_init(|| {
        let mut t = JIS0208.to_vec();
        t[8272..=8835].fill(0);
        t
    });
    R.first(table, c)
}

#[derive(Debug)]
pub(crate) struct ShiftJisEncoder;

impl ShiftJisEncoder {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl EncodeHandler for ShiftJisEncoder {
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        let Some(mut c) = c else {
            return Encoded::Finished;
        };
        let cp = c as u32;
        if cp <= 0x80 {
            out.push(cp as u8);
            return Encoded::Continue;
        }
        match c {
            '\u{A5}' => {
                out.push(0x5C);
                return Encoded::Continue;
            }
            '\u{203E}' => {
                out.push(0x7E);
                return Encoded::Continue;
            }
            '\u{FF61}'..='\u{FF9F}' => {
                out.push((cp - 0xFF61 + 0xA1) as u8);
                return Encoded::Continue;
            }
            '\u{2212}' => c = '\u{FF0D}',
            _ => {}
        }
        let Some(pointer) = shift_jis_pointer(c) else {
            return Encoded::Error(c);
        };
        let lead = pointer / 188;
        let lead_offset = if lead < 0x1F { 0x81 } else { 0xC1 };
        let trail = pointer % 188;
        let offset = if trail < 0x3F { 0x40 } else { 0x41 };
        out.push((lead + lead_offset) as u8);
        out.push((trail + offset) as u8);
        Encoded::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Encoding;
    use crate::handler::{OnError, OnUnmappable, decode_run, encode_run};

    fn dec(bytes: &[u8]) -> String {
        let mut d = ShiftJisDecoder::new();
        let mut pb = Pushback::default();
        let mut s = String::new();
        decode_run(&mut d, &mut pb, bytes, true, &mut s, OnError::Replace);
        s
    }

    fn enc(text: &str) -> Vec<u8> {
        let mut e = ShiftJisEncoder::new();
        let mut v = Vec::new();
        encode_run(&mut e, text, true, &mut v, OnUnmappable::Stop);
        v
    }

    #[test]
    fn known_text() {
        assert_eq!(dec(b"\x93\xfa\x96\x7b\x8c\xea"), "日本語");
        assert_eq!(enc("日本語"), b"\x93\xfa\x96\x7b\x8c\xea");
        assert_eq!(dec(b"\xb1\xb2\xdf"), "ｱｲﾟ");
        assert_eq!(enc("ｱｲﾟ"), b"\xb1\xb2\xdf");
        assert_eq!(dec(b"a\x80"), "a\u{80}");
        assert_eq!(enc("a\u{80}"), b"a\x80");
    }

    #[test]
    fn yen_overline_minus() {
        assert_eq!(enc("\u{A5}"), b"\\");
        assert_eq!(enc("\u{203E}"), b"~");
        assert_eq!(enc("\u{2212}"), enc("\u{FF0D}"));
        assert_eq!(enc("\u{2212}").len(), 2);
    }

    #[test]
    fn errors() {
        // Truncated lead at end of queue.
        assert_eq!(dec(b"a\x93"), "a\u{FFFD}");
        // ASCII invalid trail is read again as ASCII.
        assert_eq!(dec(b"\x93?"), "\u{FFFD}?");
        assert_eq!(dec(b"\x93\x20"), "\u{FFFD} ");
        // Non-ASCII invalid trail is swallowed.
        assert_eq!(dec(b"\x81\xFD"), "\u{FFFD}");
        assert_eq!(dec(b"\x81\x7F"), "\u{FFFD}\u{7F}");
        // Bad lead bytes.
        assert_eq!(dec(b"\xFD"), "\u{FFFD}");
        assert_eq!(dec(b"\xA0"), "\u{FFFD}");
        assert_eq!(dec(b"\xFF"), "\u{FFFD}");
        // A valid-range pair that maps to nothing.
        assert_eq!(dec(b"\x81\xAD"), "\u{FFFD}");
    }

    #[test]
    fn user_defined_range() {
        assert_eq!(dec(b"\xF0\x40"), "\u{E000}");
        assert_eq!(dec(b"\xF9\xFC"), "\u{E757}");
        // Not encodable.
        assert_eq!(enc("\u{E000}"), b"");
    }

    #[test]
    fn excluded_range_is_never_the_encoder_pointer() {
        for (p, &cp) in JIS0208.iter().enumerate() {
            if (8272..=8835).contains(&p) && cp != 0 {
                let c = char::from_u32(u32::from(cp)).unwrap();
                if let Some(q) = shift_jis_pointer(c) {
                    assert!(!(8272..=8835).contains(&q));
                }
            }
        }
    }

    #[test]
    fn round_trip_every_pointer() {
        for (p, &cp) in JIS0208.iter().enumerate() {
            if cp == 0 || cp == 0x2212 || (8836..=10715).contains(&p) {
                continue;
            }
            let c = char::from_u32(u32::from(cp)).unwrap();
            let lead = p / 188;
            let lead = lead + if lead < 0x1F { 0x81 } else { 0xC1 };
            let trail = p % 188;
            let trail = trail + if trail < 0x3F { 0x40 } else { 0x41 };
            assert_eq!(dec(&[lead as u8, trail as u8]), c.to_string(), "decode {p}");
            let bytes = enc(&c.to_string());
            assert_eq!(bytes.len(), 2, "encode {p} U+{cp:04X}");
            assert_eq!(dec(&bytes), c.to_string(), "round trip {p}");
        }
    }

    #[test]
    fn streaming_splits() {
        let input = b"a\x93\xfa\x96\x7b\xb1\x93\x20\x81\xFD\xF0\x40\x93";
        let whole = dec(input);
        for split in 0..=input.len() {
            let mut d = Encoding::for_label(b"shift_jis")
                .unwrap()
                .new_decoder_without_bom_handling();
            let mut s = String::new();
            d.decode_to_string(&input[..split], &mut s, false);
            d.decode_to_string(&input[split..], &mut s, true);
            assert_eq!(s, whole, "split {split}");
        }
    }
}
