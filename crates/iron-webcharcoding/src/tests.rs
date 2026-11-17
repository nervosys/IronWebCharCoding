//! Crate-level behaviour shared by every encoding. Per-family tests live in
//! each family's module.

use crate::*;

#[test]
fn every_ascii_compatible_encoding_round_trips_ascii() {
    for &encoding in ALL {
        if !encoding.is_ascii_compatible() {
            continue;
        }
        let text = "The quick brown fox, 0123456789 !\"#$%&'()*+,-./";
        let (bytes, _, unmappable) = encoding.encode(text);
        assert!(!unmappable, "{}", encoding.name());
        let (back, had_errors) = encoding.decode_without_bom_handling(&bytes);
        assert_eq!(back, text, "{}", encoding.name());
        assert!(!had_errors);
    }
}

#[test]
fn utf8_replaces_each_maximal_invalid_prefix_once() {
    // A truncated three-byte sequence; a lone continuation byte; C0 (never
    // valid, so it and its continuation are two errors); a surrogate, refused
    // at its second byte, after which the two continuations are lone.
    let (text, had_errors) =
        UTF_8.decode_without_bom_handling(b"a\xE2\x82b\x80c\xC0\xAFd\xED\xA0\x80e");
    assert!(had_errors);
    assert_eq!(
        text,
        "a\u{FFFD}b\u{FFFD}c\u{FFFD}\u{FFFD}d\u{FFFD}\u{FFFD}\u{FFFD}e"
    );
}

#[test]
fn a_truncated_sequence_at_the_end_is_one_replacement() {
    let (text, had_errors) = UTF_8.decode_without_bom_handling(b"ok\xF0\x9F\x98");
    assert!(had_errors);
    assert_eq!(text, "ok\u{FFFD}");
}

#[test]
fn valid_utf8_is_borrowed_not_copied() {
    let (text, _) = UTF_8.decode_without_bom_handling("héllo".as_bytes());
    assert!(matches!(text, std::borrow::Cow::Borrowed(_)));
}

#[test]
fn a_bom_overrides_the_requested_encoding() {
    let (text, used, _) = WINDOWS_1252.decode(b"\xEF\xBB\xBFcaf\xC3\xA9");
    assert_eq!(used, UTF_8);
    assert_eq!(text, "café");
    let (text, had_errors) = UTF_8.decode_with_bom_removal(b"\xEF\xBB\xBFx");
    assert_eq!((text.as_ref(), had_errors), ("x", false));
    let (text, _) = UTF_8.decode_without_bom_handling(b"\xEF\xBB\xBFx");
    assert_eq!(text, "\u{FEFF}x");
}

#[test]
fn windows_1252_decodes_its_whole_upper_half() {
    let (text, had_errors) = WINDOWS_1252.decode_without_bom_handling(b"\x80\x81\x9F\xE9");
    assert!(!had_errors, "Windows maps the undefined C1 positions to C1 controls");
    assert_eq!(text, "\u{20AC}\u{81}\u{178}\u{E9}");
}

#[test]
fn unmappable_characters_become_html_references() {
    let (bytes, output, unmappable) = WINDOWS_1252.encode("a\u{65E5}b");
    assert_eq!(output, WINDOWS_1252);
    assert!(unmappable);
    assert_eq!(&*bytes, b"a&#26085;b");
}

#[test]
fn utf16_and_replacement_encode_as_utf8() {
    assert_eq!(UTF_16LE.output_encoding(), UTF_8);
    assert_eq!(REPLACEMENT.output_encoding(), UTF_8);
    assert_eq!(&*UTF_16BE.encode("é").0, "é".as_bytes());
}

#[test]
fn x_user_defined_round_trips_every_byte() {
    let all: Vec<u8> = (0..=255).collect();
    let (text, had_errors) = X_USER_DEFINED.decode_without_bom_handling(&all);
    assert!(!had_errors);
    let (bytes, _, unmappable) = X_USER_DEFINED.encode(&text);
    assert!(!unmappable);
    assert_eq!(&*bytes, &all[..]);
}

#[test]
fn single_byte_encodings_round_trip_every_mapped_byte() {
    for &encoding in ALL {
        let Variant::SingleByte(index) = encoding.variant else {
            continue;
        };
        let bytes: Vec<u8> = (0x80..=0xFFu8)
            .filter(|b| index[usize::from(b - 0x80)] != 0)
            .collect();
        let (text, had_errors) = encoding.decode_without_bom_handling(&bytes);
        assert!(!had_errors, "{}", encoding.name());
        let (back, _, unmappable) = encoding.encode(&text);
        assert!(!unmappable, "{}", encoding.name());
        // Two bytes may share a code point, and then the first wins on
        // encode; decoding again must still give the same text.
        let (again, _) = encoding.decode_without_bom_handling(&back);
        assert_eq!(again, text, "{}", encoding.name());
    }
}

#[test]
fn streaming_decode_matches_whole_buffer_decode_at_every_split() {
    let input = "Größe: 日本語 — ✓".as_bytes();
    for split in 0..=input.len() {
        let mut decoder = UTF_8.new_decoder();
        let mut out = String::new();
        decoder.decode_to_string(&input[..split], &mut out, false);
        decoder.decode_to_string(&input[split..], &mut out, true);
        assert_eq!(out, "Größe: 日本語 — ✓", "split at {split}");
    }
}

#[test]
fn streaming_without_replacement_stops_and_resumes() {
    let mut decoder = UTF_8.new_decoder_without_bom_handling();
    let mut out = String::new();
    let (result, read) = decoder.decode_to_string_without_replacement(b"ab\xFFcd", &mut out, true);
    assert_eq!((result, read, out.as_str()), (DecoderResult::Malformed(1, 0), 3, "ab"));
    let (result, read) = decoder.decode_to_string_without_replacement(b"cd", &mut out, true);
    assert_eq!((result, read, out.as_str()), (DecoderResult::InputEmpty, 2, "abcd"));
}

#[test]
fn every_encoding_has_a_label_and_a_unique_name() {
    let mut names: Vec<_> = ALL.iter().map(|e| e.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ALL.len());
    for &encoding in ALL {
        assert!(
            labels::all().iter().any(|(_, e)| *e == encoding),
            "{}",
            encoding.name()
        );
    }
}
