"""Build/extract a minimal portable pair on an independent fresh build runner."""
from pathlib import Path
import hashlib
import json
import subprocess
import zipfile
import tomllib

root = Path.cwd()
target = root / "target" / "release"
out = root / ".local" / "fresh-portable"
out.mkdir(parents=True, exist_ok=False)
exes = ["beforesend.exe", "beforesend-desktop.exe"]
archive = out / "fresh-pair.zip"
with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as z:
    for name in exes:
        z.write(target / name, name)
with zipfile.ZipFile(archive) as z:
    assert z.testzip() is None and sorted(z.namelist()) == sorted(exes)
    for name in exes:
        assert hashlib.sha256(z.read(name)).digest() == hashlib.sha256((target / name).read_bytes()).digest()
    z.extractall(out)
for name in exes:
    assert (out / name).read_bytes() == (target / name).read_bytes()
help_result = subprocess.run([out / exes[0], "--help"], cwd=out, capture_output=True, timeout=20)
assert help_result.returncode == 0 and ("BeforeSend " + tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]).encode() in help_result.stdout
demo = subprocess.run([out / exes[0], "--demo"], cwd=out, capture_output=True, timeout=20)
assert demo.returncode == 2 and len(json.loads(demo.stdout)) == 3
print("Fresh portable extracted binaries, independent SHA-256 and CLI demo passed")
