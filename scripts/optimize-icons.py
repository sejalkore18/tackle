#!/usr/bin/env python3
"""Losslessly recompress PNGs and PNG representations inside macOS ICNS files.

Uses only Python's standard library. Pixel/filter bytes, color profiles, metadata,
and non-PNG icon representations are preserved. Run after regenerating artwork.
"""

import argparse
import struct
import zlib
from pathlib import Path

PNG = b"\x89PNG\r\n\x1a\n"


def optimize_png(data):
    if not data.startswith(PNG):
        raise ValueError("Not a PNG")
    chunks = []
    offset = len(PNG)
    while offset < len(data):
        if offset + 12 > len(data):
            raise ValueError("Truncated PNG chunk")
        size = struct.unpack_from(">I", data, offset)[0]
        end = offset + size + 12
        chunk = data[offset:end]
        if end > len(data) or zlib.crc32(chunk[4:-4]) != struct.unpack(">I", chunk[-4:])[0]:
            raise ValueError("Invalid PNG chunk length or checksum")
        chunks.append(chunk)
        offset = end
    if not chunks or chunks[-1][4:8] != b"IEND":
        raise ValueError("Missing PNG end marker")
    indices = [i for i, chunk in enumerate(chunks) if chunk[4:8] == b"IDAT"]
    if not indices or indices != list(range(indices[0], indices[-1] + 1)):
        raise ValueError("Missing or nonconsecutive PNG image data")
    original = b"".join(chunks[i][8:-4] for i in indices)
    pixels = zlib.decompress(original)
    compressed = zlib.compress(pixels, level=9)
    payload = b"IDAT" + compressed
    replacement = struct.pack(">I", len(compressed)) + payload + struct.pack(">I", zlib.crc32(payload))
    optimized = PNG + b"".join(chunks[:indices[0]]) + replacement + b"".join(chunks[indices[-1] + 1:])
    return optimized if len(optimized) < len(data) else data


def optimize_icns(data):
    if len(data) < 8 or data[:4] != b"icns" or struct.unpack_from(">I", data, 4)[0] != len(data):
        raise ValueError("Invalid ICNS header")
    chunks = []
    offset = 8
    while offset < len(data):
        if offset + 8 > len(data):
            raise ValueError("Truncated ICNS representation")
        kind, size = struct.unpack_from(">4sI", data, offset)
        if size < 8 or offset + size > len(data):
            raise ValueError("Invalid ICNS representation length")
        payload = data[offset + 8:offset + size]
        if payload.startswith(PNG):
            payload = optimize_png(payload)
        chunks.append(kind + struct.pack(">I", len(payload) + 8) + payload)
        offset += size
    payload = b"".join(chunks)
    return b"icns" + struct.pack(">I", len(payload) + 8) + payload


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", type=Path, help="PNG or ICNS files to optimize in place")
    args = parser.parse_args()
    for path in args.paths:
        original = path.read_bytes()
        try:
            optimized = optimize_png(original) if original.startswith(PNG) else optimize_icns(original)
        except (ValueError, zlib.error) as error:
            parser.error(f"{path}: {error}")
        if optimized != original:
            path.write_bytes(optimized)
        print(f"{path}: {len(original):,} → {len(optimized):,} bytes")


if __name__ == "__main__":
    main()
