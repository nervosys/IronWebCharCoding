//! ISO-2022-JP (index jis0208, plus the standard's katakana mapping).
//!
//! Follows the Encoding Standard's ISO-2022-JP decoder and encoder.

use crate::handler::{DecodeHandler, Decoded, EncodeHandler, Encoded, Pushback};
use crate::index::{Reverse, code_point};
use crate::tables::jis0208::JIS0208;

/// "index ISO-2022-JP katakana": the fullwidth forms of U+FF61..=U+FF9F, in
/// order. The standard describes this index as the Unicode compatibility
/// (NFKC) decomposition of each halfwidth character, except that the
/// halfwidth voiced and semi-voiced sound marks (U+FF9E, U+FF9F) map to the
/// standalone spacing marks U+309B and U+309C. This list is written out from
/// that description.
const KATAKANA: [char; 63] = [
    '。', '「', '」', '、', '・', 'ヲ', 'ァ', 'ィ', 'ゥ', 'ェ', 'ォ', 'ャ', 'ュ', 'ョ', 'ッ', 'ー',
    'ア', 'イ', 'ウ', 'エ', 'オ', 'カ', 'キ', 'ク', 'ケ', 'コ', 'サ', 'シ', 'ス', 'セ', 'ソ', 'タ',
    'チ', 'ツ', 'テ', 'ト', 'ナ', 'ニ', 'ヌ', 'ネ', 'ノ', 'ハ', 'ヒ', 'フ', 'ヘ', 'ホ', 'マ', 'ミ',
    'ム', 'メ', 'モ', 'ヤ', 'ユ', 'ヨ', 'ラ', 'リ', 'ル', 'レ', 'ロ', 'ワ', 'ン', '\u{309B}',
    '\u{309C}',
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DState {
    Ascii,
    Roman,
    Katakana,
    LeadByte,
    TrailByte,
    EscapeStart,
    Escape,
}

#[derive(Debug)]
pub(crate) struct Iso2022JpDecoder {
    state: DState,
    output_state: DState,
    lead: u8,
    output: bool,
}

impl Iso2022JpDecoder {
    pub(crate) fn new() -> Self {
        Self {
            state: DState::Ascii,
            output_state: DState::Ascii,
            lead: 0,
            output: false,
        }
    }
}

impl DecodeHandler for Iso2022JpDecoder {
    fn handle(&mut self, byte: Option<u8>, pushback: &mut Pushback) -> Decoded {
        match self.state {
            DState::Ascii => match byte {
                Some(0x1B) => {
                    self.state = DState::EscapeStart;
                    Decoded::Continue
                }
                Some(b @ 0x00..=0x7F) if b != 0x0E && b != 0x0F => {
                    self.output = false;
                    Decoded::One(char::from(b))
                }
                None => Decoded::Finished,
                Some(_) => {
                    self.output = false;
                    Decoded::Error
                }
            },
            DState::Roman => match byte {
                Some(0x1B) => {
                    self.state = DState::EscapeStart;
                    Decoded::Continue
                }
                Some(0x5C) => {
                    self.output = false;
                    Decoded::One('\u{A5}')
                }
                Some(0x7E) => {
                    self.output = false;
                    Decoded::One('\u{203E}')
                }
                Some(b @ 0x00..=0x7F) if b != 0x0E && b != 0x0F => {
                    self.output = false;
                    Decoded::One(char::from(b))
                }
                None => Decoded::Finished,
                Some(_) => {
                    self.output = false;
                    Decoded::Error
                }
            },
            DState::Katakana => match byte {
                Some(0x1B) => {
                    self.state = DState::EscapeStart;
                    Decoded::Continue
                }
                Some(b @ 0x21..=0x5F) => {
                    self.output = false;
                    Decoded::One(char::from_u32(0xFF61 - 0x21 + u32::from(b)).expect("katakana"))
                }
                None => Decoded::Finished,
                Some(_) => {
                    self.output = false;
                    Decoded::Error
                }
            },
            DState::LeadByte => match byte {
                Some(0x1B) => {
                    self.state = DState::EscapeStart;
                    Decoded::Continue
                }
                Some(b @ 0x21..=0x7E) => {
                    self.output = false;
                    self.lead = b;
                    self.state = DState::TrailByte;
                    Decoded::Continue
                }
                None => Decoded::Finished,
                Some(_) => {
                    self.output = false;
                    Decoded::Error
                }
            },
            DState::TrailByte => match byte {
                Some(0x1B) => {
                    self.state = DState::EscapeStart;
                    Decoded::Error
                }
                Some(b @ 0x21..=0x7E) => {
                    self.state = DState::LeadByte;
                    let pointer = (usize::from(self.lead) - 0x21) * 94 + usize::from(b) - 0x21;
                    self.output = false;
                    match code_point(&JIS0208, pointer) {
                        Some(c) => Decoded::One(c),
                        None => Decoded::Error,
                    }
                }
                _ => {
                    self.state = DState::LeadByte;
                    self.output = false;
                    Decoded::Error
                }
            },
            DState::EscapeStart => {
                if let Some(b @ (0x24 | 0x28)) = byte {
                    self.lead = b;
                    self.state = DState::Escape;
                    return Decoded::Continue;
                }
                if let Some(b) = byte {
                    pushback.prepend(&[b]);
                }
                self.output = false;
                self.state = self.output_state;
                Decoded::Error
            }
            DState::Escape => {
                let lead = self.lead;
                self.lead = 0;
                let target = match (lead, byte) {
                    (0x28, Some(0x42)) => Some(DState::Ascii),
                    (0x28, Some(0x4A)) => Some(DState::Roman),
                    (0x28, Some(0x49)) => Some(DState::Katakana),
                    (0x24, Some(0x40 | 0x42)) => Some(DState::LeadByte),
                    _ => None,
                };
                if let Some(target) = target {
                    self.state = target;
                    self.output_state = target;
                    let was_output = self.output;
                    self.output = true;
                    return if was_output {
                        Decoded::Error
                    } else {
                        Decoded::Continue
                    };
                }
                match byte {
                    Some(b) => pushback.prepend(&[lead, b]),
                    None => pushback.prepend(&[lead]),
                }
                self.output = false;
                self.state = self.output_state;
                Decoded::Error
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EState {
    Ascii,
    Roman,
    Jis0208,
}

#[derive(Debug)]
pub(crate) struct Iso2022JpEncoder {
    state: EState,
}

impl Iso2022JpEncoder {
    pub(crate) fn new() -> Self {
        Self {
            state: EState::Ascii,
        }
    }
}

impl EncodeHandler for Iso2022JpEncoder {
    fn handle(&mut self, c: Option<char>, out: &mut Vec<u8>) -> Encoded {
        static R: Reverse = Reverse::new();
        let Some(mut c) = c else {
            if self.state != EState::Ascii {
                self.state = EState::Ascii;
                out.extend_from_slice(b"\x1B(B");
            }
            return Encoded::Finished;
        };
        // "Restore" in the standard is a prepend; here it is a second pass
        // after the escape sequence has been written.
        loop {
            if matches!(self.state, EState::Ascii | EState::Roman)
                && matches!(c, '\u{0E}' | '\u{0F}' | '\u{1B}')
            {
                return Encoded::Error('\u{FFFD}');
            }
            if self.state == EState::Ascii && c.is_ascii() {
                out.push(c as u8);
                return Encoded::Continue;
            }
            if self.state == EState::Roman {
                match c {
                    '\u{A5}' => {
                        out.push(0x5C);
                        return Encoded::Continue;
                    }
                    '\u{203E}' => {
                        out.push(0x7E);
                        return Encoded::Continue;
                    }
                    _ if c.is_ascii() && c != '\\' && c != '~' => {
                        out.push(c as u8);
                        return Encoded::Continue;
                    }
                    _ => {}
                }
            }
            if c.is_ascii() && self.state != EState::Ascii {
                self.state = EState::Ascii;
                out.extend_from_slice(b"\x1B(B");
                continue;
            }
            if matches!(c, '\u{A5}' | '\u{203E}') && self.state != EState::Roman {
                self.state = EState::Roman;
                out.extend_from_slice(b"\x1B(J");
                continue;
            }
            if c == '\u{2212}' {
                c = '\u{FF0D}';
            }
            if ('\u{FF61}'..='\u{FF9F}').contains(&c) {
                c = KATAKANA[(c as u32 - 0xFF61) as usize];
            }
            // Pointers of 8836 and up cannot be written as two 94-based bytes.
            let Some(pointer) = R.first(&JIS0208, c).filter(|&p| p < 94 * 94) else {
                if self.state == EState::Jis0208 {
                    self.state = EState::Ascii;
                    out.extend_from_slice(b"\x1B(B");
                    continue;
                }
                return Encoded::Error(c);
            };
            if self.state != EState::Jis0208 {
                self.state = EState::Jis0208;
                out.extend_from_slice(b"\x1B$B");
                continue;
            }
            out.push((pointer / 94 + 0x21) as u8);
            out.push((pointer % 94 + 0x21) as u8);
            return Encoded::Continue;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Encoding;
    use crate::handler::{OnError, OnUnmappable, decode_run, encode_run};

    fn dec(bytes: &[u8]) -> String {
        let mut d = Iso2022JpDecoder::new();
        let mut pb = Pushback::default();
        let mut s = String::new();
        decode_run(&mut d, &mut pb, bytes, true, &mut s, OnError::Replace);
        s
    }

    fn enc(text: &str) -> Vec<u8> {
        let mut e = Iso2022JpEncoder::new();
        let mut v = Vec::new();
        encode_run(&mut e, text, true, &mut v, OnUnmappable::Stop);
        v
    }

    #[test]
    fn katakana_table_is_complete() {
        assert_eq!(KATAKANA.len(), 63);
        assert_eq!(KATAKANA[0], '。');
        assert_eq!(KATAKANA[0x70 - 0x61], 'ー');
        assert_eq!(KATAKANA[0x9D - 0x61], 'ン');
        // Every fullwidth form is representable in jis0208.
        for c in KATAKANA {
            assert!(JIS0208.contains(&(c as u16)), "{c}");
        }
    }

    #[test]
    fn known_text() {
        assert_eq!(enc("日本語"), b"\x1b$BF|K\\8l\x1b(B");
        assert_eq!(dec(b"\x1b$BF|K\\8l\x1b(B"), "日本語");
        assert_eq!(enc("a日b"), b"a\x1b$BF|\x1b(Bb");
        assert_eq!(dec(b"\x1b(I1\x1b(B"), "ｱ");
        assert_eq!(dec(b"\x1b(I\x21\x5f\x1b(B"), "｡ﾟ");
        // Halfwidth katakana encode as their fullwidth forms.
        assert_eq!(enc("ｱ"), enc("ア"));
        assert_eq!(enc("ﾞﾟ"), enc("\u{309B}\u{309C}"));
        assert_eq!(enc("\u{2212}"), enc("\u{FF0D}"));
        // Roman set.
        assert_eq!(enc("\u{A5}a\u{203E}"), b"\x1b(J\\a~\x1b(B");
        assert_eq!(enc("\u{A5}b"), b"\x1b(J\\b\x1b(B");
        assert_eq!(dec(b"\x1b(J\\~a\x1b(B"), "\u{A5}\u{203E}a");
        assert_eq!(enc("\u{A5}\\"), b"\x1b(J\\\x1b(B\\");
        // Ends in ASCII.
        assert!(enc("日").ends_with(b"\x1b(B"));
        assert_eq!(enc(""), b"");
    }

    #[test]
    fn encoder_errors() {
        let mut e = Iso2022JpEncoder::new();
        let mut v = Vec::new();
        assert_eq!(e.handle(Some('\u{1B}'), &mut v), Encoded::Error('\u{FFFD}'));
        assert_eq!(e.handle(Some('\u{0E}'), &mut v), Encoded::Error('\u{FFFD}'));
        assert_eq!(
            e.handle(Some('\u{E000}'), &mut v),
            Encoded::Error('\u{E000}')
        );
        // Unmappable after kanji: leave jis0208 first, then report.
        assert_eq!(e.handle(Some('日'), &mut v), Encoded::Continue);
        assert_eq!(
            e.handle(Some('\u{E000}'), &mut v),
            Encoded::Error('\u{E000}')
        );
        assert_eq!(v, b"\x1b$BF|\x1b(B");
        assert_eq!(e.handle(None, &mut v), Encoded::Finished);
        // HTML fallback goes through the encoder as ASCII.
        let mut e = Iso2022JpEncoder::new();
        let mut v = Vec::new();
        encode_run(&mut e, "日\u{E000}", true, &mut v, OnUnmappable::Html);
        assert_eq!(v, b"\x1b$BF|\x1b(B&#57344;");
    }

    #[test]
    fn decoder_errors() {
        // Escape at end of input.
        assert_eq!(dec(b"a\x1b"), "a\u{FFFD}");
        assert_eq!(dec(b"a\x1b$"), "a\u{FFFD}$");
        assert_eq!(dec(b"a\x1b("), "a\u{FFFD}(");
        // Unknown escape: lead and byte are read again.
        assert_eq!(dec(b"\x1b$Xa"), "\u{FFFD}$Xa");
        assert_eq!(dec(b"\x1bXa"), "\u{FFFD}Xa");
        assert_eq!(dec(b"\x1b(Xa"), "\u{FFFD}(Xa");
        // Truncated pair at end of input.
        assert_eq!(dec(b"\x1b$BF"), "\u{FFFD}");
        // Escape in the middle of a pair.
        assert_eq!(dec(b"\x1b$BF\x1b(Ba"), "\u{FFFD}a");
        // Invalid trail swallowed, unmapped pair.
        assert_eq!(dec(b"\x1b$BF\x80F|"), "\u{FFFD}日");
        assert_eq!(dec(b"\x1b$B\x7e\x7e"), "\u{FFFD}");
        // Shift controls and high bytes are errors in ASCII.
        assert_eq!(dec(b"\x0e\x0f\x80"), "\u{FFFD}\u{FFFD}\u{FFFD}");
        // Two consecutive escapes with no output between them: second errors.
        assert_eq!(dec(b"\x1b(B\x1b(B"), "\u{FFFD}");
        assert_eq!(dec(b"\x1b(Ba\x1b(B"), "a");
        assert_eq!(dec(b"\x1b(B\x1b(Ba"), "\u{FFFD}a");
    }

    #[test]
    fn round_trip_every_pointer() {
        for (p, &cp) in JIS0208.iter().enumerate().take(94 * 94) {
            if cp == 0 || cp == 0x2212 {
                continue;
            }
            let c = char::from_u32(u32::from(cp)).unwrap();
            let bytes = [
                0x1B,
                b'$',
                b'B',
                (p / 94 + 0x21) as u8,
                (p % 94 + 0x21) as u8,
                0x1B,
                b'(',
                b'B',
            ];
            assert_eq!(dec(&bytes), c.to_string(), "decode {p}");
            let out = enc(&c.to_string());
            assert_eq!(out.len(), 8, "encode {p} U+{cp:04X}");
            assert_eq!(dec(&out), c.to_string(), "round trip {p}");
        }
    }

    #[test]
    fn streaming_splits() {
        let input = b"a\x1b$BF|K\\\x1b(I1\x1b(J\\\x1b(B\x1b$BF\x1b(Bz\x1b$";
        let whole = dec(input);
        for split in 0..=input.len() {
            let mut d = Encoding::for_label(b"iso-2022-jp")
                .unwrap()
                .new_decoder_without_bom_handling();
            let mut s = String::new();
            d.decode_to_string(&input[..split], &mut s, false);
            d.decode_to_string(&input[split..], &mut s, true);
            assert_eq!(s, whole, "split {split}");
        }
    }
}
