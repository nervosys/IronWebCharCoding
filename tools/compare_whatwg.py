#!/usr/bin/env python3
"""Compare the generated index tables with the WHATWG's published indexes.

This is a *measurement* tool: it reads WHATWG index files from a directory
outside the repository (they must never be committed, or used to generate
anything) and prints where this crate's Unicode/ICU-derived tables differ.
DEVIATIONS.md summarises its output.

Usage: python -I tools/compare_whatwg.py <dir with index-*.txt>
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TABLES = ROOT / "crates" / "iron-webcharcoding" / "src" / "tables"
WHATWG = pathlib.Path(sys.argv[1])


def ours(file, name):
    text = (TABLES / file).read_text(encoding="utf-8")
    m = re.search(rf"pub static {name}: \[\w+; \d+\] = \[(.*?)\];", text, re.S)
    return [int(v, 16) for v in re.findall(r"0x([0-9A-F]+)", m.group(1))]


def theirs(name):
    index = {}
    for line in (WHATWG / f"index-{name}.txt").read_text(encoding="utf-8").splitlines():
        if len(line.split()) >= 2 and not line.startswith("#"):
            pointer, cp = line.split()[:2]
            index[int(pointer)] = int(cp, 16)
    return index


def compare(label, table, index, size=None):
    size = size or max(len(table), max(index) + 1)
    only_ours, only_theirs, changed = [], [], []
    for p in range(size):
        a = table[p] if p < len(table) else 0
        b = index.get(p, 0)
        if a == b:
            continue
        if not b:
            only_ours.append((p, a))
        elif not a:
            only_theirs.append((p, b))
        else:
            changed.append((p, a, b))
    total = len(only_ours) + len(only_theirs) + len(changed)
    print(f"\n## {label}: {total} pointer(s) differ")
    fmt = lambda c: f"U+{c:04X}"
    if changed:
        print(f"- different code point ({len(changed)}): " + ", ".join(
            f"{p}: ours {fmt(a)} / WHATWG {fmt(b)}" for p, a, b in changed[:40]) + (" ..." if len(changed) > 40 else ""))
    if only_theirs:
        print(f"- mapped only by WHATWG ({len(only_theirs)}): " + ", ".join(
            f"{p}:{fmt(b)}" for p, b in only_theirs[:40]) + (" ..." if len(only_theirs) > 40 else ""))
    if only_ours:
        print(f"- mapped only here ({len(only_ours)}): " + ", ".join(
            f"{p}:{fmt(a)}" for p, a in only_ours[:40]) + (" ..." if len(only_ours) > 40 else ""))
    return total


SINGLE = ["ibm866", "iso-8859-2", "iso-8859-3", "iso-8859-4", "iso-8859-5", "iso-8859-6",
          "iso-8859-7", "iso-8859-8", "iso-8859-10", "iso-8859-13", "iso-8859-14",
          "iso-8859-15", "iso-8859-16", "koi8-r", "koi8-u", "macintosh", "windows-874",
          "windows-1250", "windows-1251", "windows-1252", "windows-1253", "windows-1254",
          "windows-1255", "windows-1256", "windows-1257", "windows-1258", "x-mac-cyrillic"]

for name in SINGLE:
    compare(name, ours("single_byte.rs", name.upper().replace("-", "_")), theirs(name), 128)
compare("jis0208", ours("jis0208.rs", "JIS0208"), theirs("jis0208"))
compare("jis0212", ours("jis0212.rs", "JIS0212"), theirs("jis0212"))
compare("EUC-KR", ours("euc_kr.rs", "EUC_KR"), theirs("euc-kr"))
compare("Big5", ours("big5.rs", "BIG5"), theirs("big5"))
compare("gb18030 (two-byte)", ours("gb18030.rs", "GB18030"), theirs("gb18030"))
