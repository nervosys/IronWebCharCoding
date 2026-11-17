# Deviations from the WHATWG indexes

The algorithms are the Encoding Standard's. The index tables are generated from
Unicode Consortium and ICU data (see [`data/SOURCES.md`](data/SOURCES.md)), and
`tools/compare_whatwg.py` measures them against the WHATWG's published indexes,
which are read from outside the repository for the comparison and never used
to generate anything. Measured 16 November 2026 against the indexes dated
2024-09-18.

**Identical:** IBM866, ISO-8859-2, -3, -4, -5, -6, -7, -8, -10, -13, -14, -15,
-16, KOI8-R, macintosh, windows-874, windows-1250 to -1254, windows-1256 to
-1258, x-mac-cyrillic, jis0208 (Shift_JIS, EUC-JP, ISO-2022-JP), jis0212,
EUC-KR, and all 39,420 pointers of the gb18030 four-byte ranges.

**Differ in 167 of roughly 110,000 entries:**

| Index | Pointers | Here | WHATWG | Effect |
|---|---|---|---|---|
| Big5 | 157 (e.g. 1008, 1099–1120, 1730…) | unmapped | U+31C0–U+31CE (CJK strokes), U+9FA6 and later, U+23DA/U+23DB, … | These Big5-HKSCS sequences decode as errors. ICU's 2008 HKSCS table had them only as private-use code points, which this crate drops. |
| gb18030 (two-byte) | 6555 (A3A0) | U+E5E5 | U+3000 | A3A0 decodes to the private-use code point GB 18030 itself assigns; browsers chose IDEOGRAPHIC SPACE. The encoder refuses U+E5E5 either way, as the standard says. |
| gb18030 (two-byte) | 23767–23769, 23794, 23804, 23830 (FE51, FE52, FE53, FE6C, FE76, FE91) | U+20087, U+20089, U+200CC, U+215D7, U+2298F, U+241FE | U+E816, U+E817, U+E818, U+E831, U+E83B, U+E855 | ICU maps these to the real (supplementary) characters; WHATWG keeps the private-use code points. |
| KOI8-U | 46, 62 (0xAE, 0xBE) | U+255D, U+256C (box drawing) | U+045E, U+040E (ў, Ў) | RFC 2319 KOI8-U versus the KOI8-RU variant browsers use. |
| windows-1255 | 74 (0xCA) | unmapped | U+05BA | Microsoft's published table leaves 0xCA undefined. |

## Behaviour that follows from the data

- **gb18030 encoding refuses 25 BMP code points** rather than writing bytes
  that would decode to something else: U+E5E5 (as the standard says), the 18
  private-use code points GB 18030-2005 displaced (U+E78D–U+E796, U+E81E,
  U+E826, U+E82B, U+E82C, U+E832, U+E843, U+E854, U+E864), and the six
  private-use code points in the table above. In `encode` they are written as
  HTML numeric references. The standard's own tables encode the first 18 to
  four-byte sequences that decode differently; this crate checks and refuses.
- **jis0212 0x2237** is TILDE (U+007E) in Unicode's JIS0212.TXT. The generator
  maps it to U+FF5E, the fullwidth form, by a general rule: no multi-byte
  sequence may decode to ASCII, because that lets bytes a filter took for
  harmless arrive as `<`, `/` or `~`. With that rule the table matches WHATWG.
- **windows-125x and windows-874** decode the undefined positions in 0x80–0x9F
  to the C1 control of the same value, as Windows does and as WHATWG's indexes
  record. This is a rule in the generator, not data.

## Not deviations

- Shift_JIS agrees with Microsoft's code page 932 at every one of the 24,068
  one- and two-byte sequences, except 0xA0 and 0xFD–0xFF, which the standard
  makes errors and Windows maps to private-use code points
  (`tools/crosscheck.py` against Python's `cp932`).
- EUC-KR agrees with code page 949 at all 24,068 sequences.
