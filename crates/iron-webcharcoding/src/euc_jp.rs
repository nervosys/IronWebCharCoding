//! EUC-JP (indexes jis0208 and jis0212).
//!
//! Follows the Encoding Standard's EUC-JP decoder and encoder.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};
use crate::index::{Reverse, code_point};
use crate::tables::jis0208::JIS0208;
use crate::tables::jis0212::JIS0212;

#[derive(Debug)]
pub(crate) struct EucJpDecoder {
    jis0212: bool,
    lead: u8,
}

impl EucJpDecoder {
    pub(crate) fn new() -> Self {
        Self {
            jis0212: false,
            lead: 0,
        }
    }
}

impl DecodeHandler for EucJpDecoder {
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded {
        let Some(byte) = byte else {
            if self.lead != 0 {
                self.lead = 0;
                self.jis0212 = false;
                return Decoded::Error;
            }
            return Decoded::Finished;
        };
        if self.lead == 0x8E && (0xA1..=0xDF).contains(&byte) {
            self.lead = 0;
            return Decoded::One(
                char::from_u32(0xFF61 - 0xA1 + u32::from(byte)).expect("katakana"),
            );
        }
        if self.lead == 0x8F && (0xA1..=0xFE).contains(&byte) {
            self.jis0212 = true;
            self.lead = byte;
            return Decoded::Continue;
        }
        if self.lead != 0 {
            let lead = self.lead;
            self.lead = 0;
            let mut found = None;
            if (0xA1..=0xFE).contains(&lead) && (0xA1..=0xFE).contains(&byte) {
                let pointer = (usize::from(lead) - 0xA1) * 94 + usize::from(byte) - 0xA1;
                found = code_point(
                    if self.jis0212 {
                        &JIS0212[..]
                    } else {
                        &JIS0208[..]
                    },
                    pointer,
                );
            }
            self.jis0212 = false;
            if let Some(c) = found {
                return Decoded::One(c);
            }
            if byte.is_ascii() {
                pushback.prepend(&[byte]);
            }
            return Decoded::Error;
        }
        match byte {
            0x00..=0x7F => Decoded::One(char::from(byte)),
            0x8E | 0x8F | 0xA1..=0xFE => {
                self.lead = byte;
                Decoded::Continue
            }
            _ => Decoded::Error,
        }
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
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        static R: Reverse = Reverse::new();
        let Some(mut c) = c else {
            return Encoded::Finished;
        };
        if c.is_ascii() {
            out.push(c as u8);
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
                out.push(0x8E);
                out.push((c as u32 - 0xFF61 + 0xA1) as u8);
                return Encoded::Continue;
            }
            '\u{2212}' => c = '\u{FF0D}',
            _ => {}
        }
        // Pointers of 8836 and up (the IBM extension rows) have no EUC-JP
        // two-byte form, and cannot be produced by the decoder.
        match R.first(&JIS0208, c) {
            Some(pointer) if pointer < 94 * 94 => {
                out.push((pointer / 94 + 0xA1) as u8);
                out.push((pointer % 94 + 0xA1) as u8);
                Encoded::Continue
            }
            _ => Encoded::Error(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Encoding;
    use crate::handler::{OnError, OnUnmappable, decode_run, encode_run};

    fn dec(bytes: &[u8]) -> String {
        let mut d = EucJpDecoder::new();
        let mut pb = Pushback::default();
        let mut s = String::new();
        decode_run(&mut d, &mut pb, bytes, true, &mut s, OnError::Replace);
        s
    }

    fn enc(text: &str) -> Vec<u8> {
        let mut e = EucJpEncoder::new();
        let mut v = Vec::new();
        encode_run(&mut e, text, true, &mut v, OnUnmappable::Stop);
        v
    }

    #[test]
    fn known_text() {
        assert_eq!(dec(b"\xc6\xfc\xcb\xdc\xb8\xec"), "日本語");
        assert_eq!(enc("日本語"), b"\xc6\xfc\xcb\xdc\xb8\xec");
        assert_eq!(dec(b"\x8e\xb1\x8e\xb2\x8e\xdf"), "ｱｲﾟ");
        assert_eq!(enc("ｱｲﾟ"), b"\x8e\xb1\x8e\xb2\x8e\xdf");
        assert_eq!(enc("\u{A5}\u{203E}"), b"\\~");
        assert_eq!(enc("\u{2212}"), enc("\u{FF0D}"));
    }

    #[test]
    fn jis0212_three_byte() {
        let p = JIS0212.iter().position(|&v| v != 0).unwrap();
        let bytes = [0x8F, (p / 94 + 0xA1) as u8, (p % 94 + 0xA1) as u8];
        assert_eq!(
            dec(&bytes),
            char::from_u32(u32::from(JIS0212[p])).unwrap().to_string()
        );
        // Row 2 (0xA2), cell 0xAF is U+02D8 in JIS X 0212.
        assert_eq!(dec(b"\x8f\xa2\xaf"), "\u{02D8}");
    }

    #[test]
    fn errors() {
        assert_eq!(dec(b"a\xc6"), "a\u{FFFD}");
        assert_eq!(dec(b"\x8e"), "\u{FFFD}");
        assert_eq!(dec(b"\x8f\xa1"), "\u{FFFD}");
        // ASCII invalid trail is read again.
        assert_eq!(dec(b"\xc6x"), "\u{FFFD}x");
        assert_eq!(dec(b"\x8ex"), "\u{FFFD}x");
        assert_eq!(dec(b"\x8f\xa1x"), "\u{FFFD}x");
        // The jis0212 flag does not leak into the next character.
        assert_eq!(dec(b"\x8f\xa1x\xc6\xfc"), "\u{FFFD}x日");
        // Non-ASCII invalid trail is swallowed.
        assert_eq!(dec(b"\xc6\x80"), "\u{FFFD}");
        assert_eq!(dec(b"\x8e\xe0"), "\u{FFFD}");
        // Invalid lead bytes.
        assert_eq!(dec(b"\x80\xa0\xff"), "\u{FFFD}\u{FFFD}\u{FFFD}");
    }

    #[test]
    fn round_trip_every_pointer() {
        for (p, &cp) in JIS0208.iter().enumerate().take(94 * 94) {
            if cp == 0 || cp == 0x2212 {
                continue;
            }
            let c = char::from_u32(u32::from(cp)).unwrap();
            let bytes = [(p / 94 + 0xA1) as u8, (p % 94 + 0xA1) as u8];
            assert_eq!(dec(&bytes), c.to_string(), "decode {p}");
            let out = enc(&c.to_string());
            assert_eq!(out.len(), 2, "encode {p} U+{cp:04X}");
            assert_eq!(dec(&out), c.to_string(), "round trip {p}");
        }
        for (p, &cp) in JIS0212.iter().enumerate() {
            if cp == 0 {
                continue;
            }
            let bytes = [0x8F, (p / 94 + 0xA1) as u8, (p % 94 + 0xA1) as u8];
            assert_eq!(
                dec(&bytes),
                char::from_u32(u32::from(cp)).unwrap().to_string()
            );
        }
    }

    #[test]
    fn streaming_splits() {
        let input = b"a\xc6\xfc\x8e\xb1\x8f\xa2\xaf\xc6x\x8f\xa1x\xc6";
        let whole = dec(input);
        for split in 0..=input.len() {
            let mut d = Encoding::for_label(b"euc-jp")
                .unwrap()
                .new_decoder_without_bom_handling();
            let mut s = String::new();
            d.decode_to_string(&input[..split], &mut s, false);
            d.decode_to_string(&input[split..], &mut s, true);
            assert_eq!(s, whole, "split {split}");
        }
    }
}
