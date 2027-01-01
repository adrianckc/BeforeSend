"""Called only by explicit local GUI action; framed bytes in, labels out."""
import importlib.metadata
import json
import struct
import sys

def main():
    if importlib.metadata.version("magika") != "1.0.3":
        return 2
    from magika import Magika
    source = sys.stdin.buffer
    def read(n):
        data = source.read(n)
        if len(data) != n:
            raise ValueError("incomplete input")
        return data
    count = struct.unpack("<I", read(4))[0]
    if not 1 <= count <= 50:
        return 2
    model = Magika()
    rows = []
    total = 0
    for _ in range(count):
        size = struct.unpack("<I", read(4))[0]
        total += size
        if size > 8 * 1024**2 or total > 64 * 1024**2:
            return 2
        result = model.identify_bytes(read(size))
        rows.append({"label": str(result.output.label), "score": float(result.score),
                     "extensions": list(result.output.extensions)})
    if source.read(1):
        return 2
    print(json.dumps(rows, allow_nan=False, separators=(",", ":")))
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
