#!/usr/bin/env python3
"""Compare IronWebCharCoding's decoding of every 1- and 2-byte sequence with
Python's own codec for the same code page: an independent implementation used
only as a test oracle (nothing from it is shipped).

Usage: python -I tools/crosscheck.py <dump file> <python codec>
"""
import sys

dump, codec = sys.argv[1], sys.argv[2]
same = differ = 0
examples = []
for line in open(dump, encoding="utf-8"):
    hexs, ours = line.rstrip("\n").split("\t")
    raw = bytes.fromhex(hexs)
    try:
        theirs = " ".join(f"{ord(c):04X}" for c in raw.decode(codec))
    except UnicodeDecodeError:
        theirs = "ERR"
    if theirs == ours:
        same += 1
    else:
        differ += 1
        if len(examples) < 25:
            examples.append(f"  {hexs}: ours {ours}  {codec} {theirs}")
print(f"{codec}: {same} agree, {differ} differ")
print("\n".join(examples))
