"""Microsoft Office rendering acceptance, synthetic files only; run on Windows.
Requires installed Word/Excel/PowerPoint, pywin32, python-docx, openpyxl, python-pptx, Pillow, PyMuPDF.
No existing process of the tested Office app may be running. No user documents or Office settings changed.
"""
from pathlib import Path
from xml.etree import ElementTree as ET
import sys, json, hashlib, subprocess, tempfile, zipfile, os, time
import fitz
from docx import Document
from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from openpyxl import Workbook
from openpyxl.chart import BarChart, Reference
from pptx import Presentation
from pptx.util import Inches
from PIL import Image, ImageDraw
from win32com.client import DispatchEx

ROOT=Path(__file__).resolve().parents[1]
PROFILE=os.environ.get("BEFORESEND_PROFILE","debug")
assert PROFILE in ("debug","release"),PROFILE
CLI=ROOT/"target"/PROFILE/"beforesend.exe"
CORE="docProps/core.xml"
MARKER="BS_SYNTH_PRIVATE_AUTHOR"
root=Path(tempfile.mkdtemp(prefix="office-render-", dir=ROOT/".local"))
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def run(*args):return subprocess.run([str(CLI),*(str(a) for a in args)],capture_output=True,timeout=30)
def scan(p):
    r=run("scan",p)
    assert r.returncode in (0,1,2),r.stderr.decode(errors="replace")
    return json.loads(r.stdout)[0]["report"]
def copy(src,dst,expected=True):
    before=sha(src); result=run("clean-office",src,dst,before)
    assert sha(src)==before
    if not expected:
        assert result.returncode!=0 and not dst.exists(),(src.name,result.stdout,result.stderr)
        return
    assert result.returncode==0,(src.name,result.stderr.decode(errors="replace"))
    with zipfile.ZipFile(src) as a,zipfile.ZipFile(dst) as b:
        assert set(a.namelist())==set(b.namelist()) and not list(ET.fromstring(b.read(CORE)))
        assert all(a.read(k)==b.read(k) for k in a.namelist() if k!=CORE)
    return json.loads(result.stdout)
def word(field=False):
    doc=Document()
    doc.core_properties.author=MARKER
    doc.core_properties.title="SYNTHETIC_PRIVATE_TITLE"
    doc.sections[0].header.paragraphs[0].text="BEFORESEND SYNTHETIC HEADER"
    doc.sections[0].footer.paragraphs[0].text="SYNTHETIC FOOTER"
    doc.add_heading("Synthetic Office review",0)
    doc.add_paragraph("Synthetic text \u9999\u6e2f\u7e41\u9ad4\u4e2d\u6587")
    table=doc.add_table(rows=2,cols=2)
    table.cell(0,0).text="Item";table.cell(0,1).text="Amount"
    table.cell(1,0).text="Alpha";table.cell(1,1).text="42"
    if field:
        fld=OxmlElement("w:fldSimple");fld.set(qn("w:instr")," AUTHOR ")
        runel=OxmlElement("w:r");t=OxmlElement("w:t");t.text=MARKER;runel.append(t);fld.append(runel);doc.add_paragraph()._p.append(fld)
    doc.add_page_break();doc.add_heading("Page two",1);doc.add_paragraph("Body preservation check.")
    p=root/("word-field.docx" if field else "word.docx");doc.save(p);return p
def excel(hidden=False):
    book=Workbook(); sheet=book.active;sheet.title="Report"
    book.properties.creator=MARKER;book.properties.title="SYNTHETIC_PRIVATE_TITLE"
    sheet.append(["Item","Value"]);sheet.append(["Alpha",12]);sheet.append(["Beta",30]);sheet.append(["Sum","=SUM(B2:B3)"])
    if hidden:
        hs=book.create_sheet("Private");hs["A1"]=7;hs["B1"]="BS_HIDDEN_PRIVATE";hs.sheet_state="hidden";sheet["B4"]="=SUM(B2:B3)+Private!A1"
    chart=BarChart();chart.title="Values";chart.add_data(Reference(sheet,min_col=2,min_row=1,max_row=3),titles_from_data=True);chart.set_categories(Reference(sheet,min_col=1,min_row=2,max_row=3));sheet.add_chart(chart,"D2")
    sheet.print_area="A1:M18";sheet.column_dimensions["A"].width=15
    p=root/("excel-hidden.xlsx" if hidden else "excel.xlsx");book.save(p);return p
def ppt(notes=False):
    deck=Presentation();deck.core_properties.author=MARKER;deck.core_properties.title="SYNTHETIC_PRIVATE_TITLE"
    slide=deck.slides.add_slide(deck.slide_layouts[6]);slide.shapes.add_textbox(Inches(.5), Inches(.5), Inches(6), Inches(1)).text="Synthetic slide 1"
    img=Image.new("RGB",(120,80),"white");draw=ImageDraw.Draw(img);draw.rectangle((12,12,108,68),outline="navy",width=5);draw.line((12,12,108,68),fill="navy",width=3);image=root/"synthetic.png";img.save(image)
    slide.shapes.add_picture(str(image),Inches(1),Inches(2),width=Inches(3))
    slide2=deck.slides.add_slide(deck.slide_layouts[6]);slide2.shapes.add_textbox(Inches(1), Inches(1), Inches(5), Inches(1)).text="Synthetic slide 2"
    if notes: slide.notes_slide.notes_text_frame.text="BS_SPEAKER_NOTE_PRIVATE"
    p=root/("ppt-notes.pptx" if notes else "ppt.pptx");deck.save(p);return p
def office_processes(kind):
    name={"word":"WINWORD","excel":"EXCEL","ppt":"POWERPNT"}[kind]
    cmd=f"Get-Process {name} -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id"
    p=subprocess.run(["powershell.exe","-NoProfile","-Command",cmd],capture_output=True,text=True)
    return p.stdout.strip()
def export_native(kind,src,dst):
    assert not office_processes(kind),"Existing Office process; will not take over"
    app=None;doc=None
    try:
        if kind=="word":
            app=DispatchEx("Word.Application")
            doc=app.Documents.Open(str(src),ConfirmConversions=False,ReadOnly=True,AddToRecentFiles=False,Visible=False,OpenAndRepair=False)
            doc.ExportAsFixedFormat(str(dst),17)
            return {"version":str(app.Version),"pages":int(doc.ComputeStatistics(2)), "text":doc.Content.Text}
        if kind=="excel":
            app=DispatchEx("Excel.Application")
            doc=app.Workbooks.Open(str(src),UpdateLinks=0,ReadOnly=True,AddToMru=False)
            doc.Worksheets(1).Calculate()
            info={"version":str(app.Version),"formula":doc.Worksheets(1).Range("B4").Formula,"result":doc.Worksheets(1).Range("B4").Value,"sheets":doc.Worksheets.Count,"charts":doc.Worksheets(1).ChartObjects().Count}
            doc.ExportAsFixedFormat(0,str(dst))
            return info
        if kind=="ppt":
            app=DispatchEx("PowerPoint.Application")
            doc=app.Presentations.Open(str(src),ReadOnly=-1,Untitled=0,WithWindow=0)
            info={"version":str(app.Version),"slides":doc.Slides.Count,"first_text":doc.Slides(1).Shapes(1).TextFrame.TextRange.Text}
            doc.SaveAs(str(dst),32)
            return info
    finally:
        if doc is not None:
            if kind in ("word","excel"):doc.Close(False)
            else:doc.Close()
        if app is not None:app.Quit()
def pdf_content(path):
    with fitz.open(path) as d:
        return [{"text":p.get_text(), "size":tuple(p.rect), "pixel_sha":hashlib.sha256(p.get_pixmap(matrix=fitz.Matrix(1.5,1.5),alpha=False).samples).hexdigest()} for p in d]
    return []
def normal(kind,src):
    original=sha(src);dst=root/("review-"+src.name);copy(src,dst);newhash=sha(dst)
    a=root/(src.stem+"-orig.pdf");b=root/(src.stem+"-review.pdf")
    first=export_native(kind,src,a)
    # COM Quit can return just before the agent-created server exits.
    # Wait only for absence; never terminate or attach to an existing Office process.
    deadline=time.monotonic()+15
    while office_processes(kind) and time.monotonic()<deadline:
        time.sleep(0.5)
    assert not office_processes(kind),"Office still running after export; will not take over"
    second=export_native(kind,dst,b)
    page1=pdf_content(a);page2=pdf_content(b)
    assert first==second,(first,second)
    if kind=="excel": assert first["formula"]=="=SUM(B2:B3)" and first["result"]==42.0 and first["charts"]==1 and first["sheets"]==1
    if kind=="ppt": assert first["slides"]==2 and first["first_text"]=="Synthetic slide 1"
    if kind=="word": assert first["pages"]==2 and "Body preservation check." in first["text"]
    assert len(page1)==2
    assert page1==page2,(kind,"render differs",len(page1),len(page2))
    assert page1 and any(p["text"].strip() for p in page1)
    assert sha(src)==original and sha(dst)==newhash
    print("PASS Microsoft Office",kind,len(page1),"pages; pixel hashes, text, application semantics and both source hashes identical",flush=True)
    return {"format":kind,"pages":len(page1),"application":first,"page_hashes":[x["pixel_sha"] for x in page1]}
def edge():
    for p,code in [(word(True),"office_field_reference"),(excel(True),"excel_hidden_sheet")]:
        findings=scan(p)["findings"];assert code in [x["code"] for x in findings],(code,findings)
        copy(p,root/("refused-"+p.name),False)
        print("PASS refused",p.name,code,flush=True)
    p=ppt(True); assert "powerpoint_notes" in [x["code"] for x in scan(p)["findings"]]
    dst=root/"review-notes.pptx";r=copy(p,dst)
    assert any(x["code"]=="powerpoint_notes" for x in r["output"]["findings"])
    with zipfile.ZipFile(dst) as z:assert any(b"BS_SPEAKER_NOTE_PRIVATE" in z.read(n) for n in z.namelist() if n.startswith("ppt/notesSlides/") and n.endswith(".xml"))
    print("PASS notes retained and explicitly warned",flush=True)
    return {"word_field":"refused","excel_hidden":"refused","ppt_notes":"retained_with_warning"}
if __name__=="__main__":
    print("Output:",root,flush=True)
    mode=sys.argv[1] if len(sys.argv)>1 else "all"
    results=[]
    if mode in ("all","edge"):results.append(edge())
    for kind,make in [("word",word),("excel",excel),("ppt",ppt)]:
        if mode in ("all",kind): results.append(normal(kind,make()))
    (root/"acceptance.json").write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding="utf-8")
