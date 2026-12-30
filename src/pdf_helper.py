"""Embedded in the CLI. Never accept a filename or execute document actions."""
import sys, io, os
cap = 256 * 1024 * 1024
if os.name == "nt":
    import ctypes as c
    # JOBOBJECT_EXTENDED_LIMIT_INFORMATION, x64 only. Fail closed.
    if c.sizeof(c.c_void_p) != 8:
        sys.exit(5)
    k = c.WinDLL("kernel32")
    k.CreateJobObjectW.restype = c.c_void_p
    job = c.c_void_p(k.CreateJobObjectW(None, None))
    limits = c.create_string_buffer(144)
    c.c_uint32.from_buffer(limits, 16).value = 0x100
    c.c_size_t.from_buffer(limits, 112).value = cap
    if not (job and k.SetInformationJobObject(job, 9, limits, 144)
            and k.AssignProcessToJobObject(job, c.c_void_p(-1))):
        sys.exit(5)
elif sys.platform.startswith("linux"):
    import resource
    resource.setrlimit(resource.RLIMIT_AS, (cap, cap))
else:
    sys.exit(5)

# Deliberately reject unreviewed versions before importing package code.
# 7.4.2 is the reviewed/tested release; 7.4.1 patched GHSA-rvrg-hgq3-7xhv.
from importlib import metadata
try:
    candidates = [d for d in metadata.distributions(path=[sys.argv[1]])
                  if d.metadata.get("Name", "").lower() == "pypdf"]
    if len(candidates) != 1 or candidates[0].version != "7.4.2":
        sys.exit(6)
except (OSError, ValueError):
    sys.exit(6)
sys.path.append(sys.argv[1])
import pypdf
if pypdf.__version__ != "7.4.2":
    sys.exit(6)
from pypdf import PdfReader
try:
    pdf = PdfReader(io.BytesIO(sys.stdin.buffer.read(8 * 1024 * 1024)), strict=True)
    if pdf.is_encrypted:
        sys.exit(2)
    if len(pdf.pages) > 32:
        sys.exit(3)
    text = bytearray()
    missing = False
    for page in pdf.pages:
        line = page.extract_text().encode("utf8")
        missing |= not line.strip()
        text.extend(line + b"\n")
        if len(text) > 512 * 1024:
            sys.exit(3)
    sys.stdout.buffer.write(text)
    if missing or not text:
        sys.exit(4)
except (MemoryError, RecursionError):
    sys.exit(3)
