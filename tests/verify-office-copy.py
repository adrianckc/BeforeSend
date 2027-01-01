"""Synthetic Office interoperability and refusal checks against the actual CLI.
Requires local python-docx/openpyxl/python-pptx. Creates no outputs outside .local."""
from pathlib import Path
import hashlib, json, subprocess, tempfile, warnings, zipfile, os, sys
from docx import Document
from openpyxl import Workbook, load_workbook
from pptx import Presentation
from pptx.util import Inches
from xml.etree import ElementTree as ET
root=Path.cwd()
profile=sys.argv[1] if len(sys.argv)>1 else "debug"
assert profile in ("debug","release"),profile
cli=root/"target"/profile/("beforesend.exe" if os.name=="nt" else "beforesend")
out=Path(tempfile.mkdtemp(prefix="office-copy-",dir=root/".local"))
CORE="docProps/core.xml"
SECRET="Synthetic Private Author demo@example.invalid"
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(*args):return subprocess.run([str(cli),*(str(a) for a in args)],capture_output=True)
def scan(p):
    r=run("scan",p)
    assert r.returncode==2,r.stderr
    return json.loads(r.stdout)[0]["report"]
def copy(src,dst,sha=None,ok=True):
    before=src.read_bytes()
    if sha is None:sha=digest(src)
    proc=run("clean-office",src,dst,sha)
    assert (proc.returncode==0)==ok,(src.name,proc.returncode,proc.stderr.decode(errors="replace"))
    assert src.read_bytes()==before
    if ok:
        report=json.loads(proc.stdout)
        assert report["source"]["sha256"]==sha and report["output"]["sha256"]==digest(dst)
        assert report["output"]["limitations"]
        assert not any(f["code"]=="office_author" for f in report["output"]["findings"])
        assert SECRET not in proc.stdout.decode()
        with zipfile.ZipFile(src) as a, zipfile.ZipFile(dst) as b:
            assert b.testzip() is None and not b.comment
            assert set(a.namelist())==set(b.namelist())
            for n in a.namelist():
                if n!=CORE:assert a.read(n)==b.read(n),n
            assert not list(ET.fromstring(b.read(CORE)))
            assert SECRET.encode() not in b.read(CORE)
        return report
    else:
        assert not dst.exists(),dst
def variant(src,name,change,extra=None):
    p=out/name
    with zipfile.ZipFile(src) as a, zipfile.ZipFile(p,"w",compression=zipfile.ZIP_DEFLATED) as b:
        for n in a.namelist():b.writestr(n,change(n,a.read(n)))
        if extra:
            for n,d in extra:b.writestr(n,d)
    return p
d=Document();d.add_paragraph("SYNTHETIC VISIBLE WORD TEXT");d.core_properties.author=SECRET;d.core_properties.title="Private title";word=out/"source.docx";d.save(word)
w=Workbook();w.active["A1"]="SYNTHETIC VISIBLE EXCEL CELL";w.properties.creator=SECRET;w.properties.title="Private title";excel=out/"source.xlsx";w.save(excel)
r=Presentation();slide=r.slides.add_slide(r.slide_layouts[6]);slide.shapes.add_textbox(Inches(1), Inches(1), Inches(4), Inches(1)).text="SYNTHETIC VISIBLE SLIDE TEXT";r.core_properties.author=SECRET;r.core_properties.title="Private title";ppt=out/"source.pptx";r.save(ppt)
for src in (word,excel,ppt):
    report=scan(src)
    assert any(f["code"]=="office_author" for f in report["findings"])
    dst=out/("review-copy"+src.suffix)
    c=copy(src,dst)
    # Independently reopen using each format's mature parser.
    if src==word:
        doc=Document(dst);assert doc.paragraphs[0].text=="SYNTHETIC VISIBLE WORD TEXT" and not doc.core_properties.author
        assert any(f["code"]=="office_custom_data" for f in c["output"]["findings"])
    elif src==excel:
        book=load_workbook(dst);assert book.active["A1"].value=="SYNTHETIC VISIBLE EXCEL CELL" and book.properties.creator != SECRET
    else:
        deck=Presentation(dst);assert deck.slides[0].shapes[0].text=="SYNTHETIC VISIBLE SLIDE TEXT" and not deck.core_properties.author
    print("PASS real",src.suffix,"independent parser read-back, non-core parts byte-identical")
    old=dst.read_bytes()
    collision=run("clean-office",src,dst,digest(src))
    assert collision.returncode!=0 and dst.read_bytes()==old
    copy(src,out/("stale"+src.suffix),"0"*64,False)
    copy(src,out/("demo@example.invalid"+src.suffix),ok=False)
    same=run("clean-office",src,src,digest(src))
    assert same.returncode!=0 and digest(src)==report["sha256"]
# Active content/protected packages and malformed metadata fail without emitting a file.
cases=[
 ("signature.docx",word,lambda n,d:d,[("_xmlsignatures/sig1.xml",b"<Signature/>")],"office_signed"),
 ("macro.docx",word,lambda n,d:d,[("word/vbaProject.bin",b"SYNTHETIC")],"office_embedded"),
 ("cache.xlsx",excel,lambda n,d:d,[("xl/pivotCache/pivotCacheRecords1.xml",b"<records/>")],"office_cached_data"),
 ("protected.xlsx",excel,lambda n,d:d.replace(b"<workbookProtection/>",b'<workbookProtection lockStructure="1"/>') if n=="xl/workbook.xml" else d,None,"office_protected"),
 ("field.docx",word,lambda n,d:d.replace(b"</w:p>",b"<w:r><w:instrText>AUTHOR</w:instrText></w:r></w:p>",1) if n=="word/document.xml" else d,None,"office_field_reference"),
 ("external.docx",word,lambda n,d:d.replace(b"</Relationships>",b'<Relationship Id="r9999" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.invalid/" TargetMode="External"/></Relationships>') if n=="_rels/.rels" else d,None,"office_external_link"),
 ("hidden.xlsx",excel,lambda n,d:d.replace(b'state="visible"',b'state="hidden"') if n=="xl/workbook.xml" else d,None,"excel_hidden_sheet"),
 ("traversal.docx",word,lambda n,d:d,[("../outside.txt",b"SYNTHETIC")],"archive_unsafe_path"),
 ("duplicate.docx",word,lambda n,d:d,[("DOCPROPS/CORE.XML",b"<core/>")],None),
 ("doctype.docx",word,lambda n,d:b'<!DOCTYPE cp:coreProperties [<!ENTITY x "SECRET">]><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties">&x;</cp:coreProperties>' if n==CORE else d,None,None),
 ("badmain.docx",word,lambda n,d:b"<notWord/>" if n=="word/document.xml" else d,None,None),
 ("badtype.docx",word,lambda n,d:d.replace(b"wordprocessingml.document.main+xml",b"spreadsheetml.sheet.main+xml") if n=="[Content_Types].xml" else d,None,None),
 ("badrel.docx",word,lambda n,d:d.replace(b'Target="docProps/core.xml"',b'Target="foo/core.xml"') if n=="_rels/.rels" else d,None,None),
 ("oversize.docx",word,lambda n,d:d,[("word/media/limit.bin",b"x"*(2*1024*1024+1))],None),
]
for name,base,change,extra,code in cases:
    p=variant(base,name,change,extra)
    report=scan(p)
    if code:assert code in [f["code"] for f in report["findings"]],(name,report["findings"])
    copy(p,out/("refused-"+name),ok=False)
    print("PASS refused",name)
print("PASS 3 real OOXML copy/reopen cases, 12 explicit source/output guards and 14 malformed/high-risk package refusals.")
