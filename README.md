# IronWebCharCoding

The character encodings of the web — UTF-8, UTF-16, 28 single-byte encodings,
Shift_JIS, EUC-JP, ISO-2022-JP, GBK, gb18030, Big5, EUC-KR, x-user-defined and
replacement — decoded and encoded by the algorithms of the
[WHATWG Encoding Standard](https://encoding.spec.whatwg.org/), in safe Rust.

```rust
use iron_webcharcoding::{Encoding, SHIFT_JIS};

let (text, used, had_errors) = SHIFT_JIS.decode(b"\x93\xfa\x96\x7b");
assert_eq!(text, "日本");

let latin1 = Encoding::for_label(b"latin1").unwrap();   // windows-1252, as browsers do
let (bytes, _, unmappable) = latin1.encode("café 日本");  // "caf\xE9 &#26085;&#26412;"
```

## Why another one

[`encoding_rs`](https://github.com/hsivonen/encoding_rs) is the reference
implementation and an excellent one. Its licence is
`(Apache-2.0 OR MIT) AND BSD-3-Clause`: the BSD part covers the index tables
it derives from WHATWG's data files, and that obligation flows to everything
that depends on it.

IronWebCharCoding implements the same algorithms but **builds every index
table from the Unicode Consortium's and ICU's vendor mapping files**, published
under the Unicode License v3. Its licence is `(MIT OR Apache-2.0) AND
Unicode-3.0`, with no BSD-3-Clause component. [`data/SOURCES.md`](data/SOURCES.md)
records where each table comes from and how it is converted;
`tools/gen_tables.py` does the conversion and can verify the committed tables
are current.

The price is fidelity at the margins. Where WHATWG's tables and the vendors'
disagree — most visibly Big5, where WHATWG includes the Hong Kong (HKSCS)
additions and Microsoft's code page 950 does not — this crate follows the
vendor. [`DEVIATIONS.md`](DEVIATIONS.md) lists every known difference. For
text produced by Windows (OLE property sets, legacy CAD and Office files) the
vendor tables are, if anything, the more faithful choice.

## Dropping in for encoding_rs

`crates/encoding_rs-compat` is a crate *named* `encoding_rs` that re-exports
this one with `encoding_rs`'s commonly used API. A workspace whose dependencies
use `encoding_rs` 0.8 can remove it from the tree:

```toml
[patch.crates-io]
encoding_rs = { git = "https://github.com/nervosys/IronWebCharCoding" }
```

The facade covers `for_label`, `decode*`, `encode`, the streaming
`decode_to_string`/`encode_from_utf8_to_vec` families and the encoding
statics. The buffer-oriented streaming calls and the `mem` module are not
provided, so code needing them fails to compile rather than behaving
differently.

## Differences from encoding_rs's API

- `Decoder` and `Encoder` grow their output `String`/`Vec`; `OutputFull` is
  never returned.
- `DecoderResult::Malformed` always carries `(1, 0)`; the decoder has already
  re-queued whatever bytes the standard says to read again.
- No SIMD fast paths: decoding is a straightforward state machine, with valid
  UTF-8 and pure-ASCII input borrowed rather than copied.

## Licence

Code: MIT or Apache-2.0, at your option. Generated tables: derived from
Unicode Consortium and ICU data under the Unicode License v3
([`LICENSE-UNICODE`](LICENSE-UNICODE)).
