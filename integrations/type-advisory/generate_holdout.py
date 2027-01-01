"""Predeclared holdout: new payloads and independently assigned extensions."""
from pathlib import Path
import hashlib,io,json,random,zipfile,csv
from PIL import Image,ImageDraw
from docx import Document
from openpyxl import Workbook
from reportlab.pdfgen import canvas
from reportlab.lib.utils import ImageReader
from pypdf import PdfWriter
ROOT=Path(__file__).resolve().parent
D=ROOT/"holdout";D.mkdir(exist_ok=False)
rng=random.Random(821413)
truth=[]
kinds={"png":"png","jpeg":"jpg","gif":"gif","webp":"webp","tiff":"tiff","bmp":"bmp","pdf":"pdf","json":"json","csv":"csv","html":"html","svg":"svg","rtf":"rtf","docx":"docx","xlsx":"xlsx","zip":"zip","xml":"xml"}
def record(p,kind,label,expected):
    truth.append(dict(file=p.name,truth=kind,group=label,mismatch=expected,sha256=hashlib.sha256(p.read_bytes()).hexdigest()))
def image(i):
    im=Image.new("RGB",(64+i*2,70+i),(rng.randrange(256),rng.randrange(256),rng.randrange(256)))
    draw=ImageDraw.Draw(im)
    draw.rectangle((2,3,30,45),fill=(rng.randrange(256),84,171))
    draw.text((3,5),"Lab "+str(i),fill=(255,255,255))
    return im
for kind,ext in kinds.items():
    for i in range(20):
        actual=ext if i<10 else ("pdf" if ext!="pdf" else "png")
        if i>=15:actual="docx" if ext!="docx" else "jpg"
        p=D/f"{kind}-{i:02}.{actual}"
        token="synthetic-"+kind+"-"+str(i)+"-"+str(rng.randrange(10**9))
        if kind in {"png","jpeg","gif","webp","tiff","bmp"}:
            image(i).save(p,format=kind.upper() if kind!="jpeg" else "JPEG")
        elif kind=="pdf":
            c=canvas.Canvas(str(p),pagesize=(300,400))
            c.drawString(12,370,token)
            c.drawString(12,340,"example.invalid")
            if i%3==0:c.drawImage(ImageReader(image(i)),10,100,width=90,height=120)
            c.showPage();c.save()
        elif kind=="json": p.write_text(json.dumps([{"id":j,"item":token,"amount":i*j} for j in range(11+i)],indent=i%3),encoding="utf-8")
        elif kind=="csv": p.write_text("name,item,total\n"+"".join(f"{token},{j},{i*j}\n" for j in range(15+i)),encoding="utf-8")
        elif kind=="html":p.write_text(f"<!DOCTYPE html><html><head><title>{token}</title></head><body><main><h1>Sample</h1>"+("<p>Generated analysis for fixture.</p>"*(i+1))+"</main></body></html>",encoding="utf-8")
        elif kind=="svg":p.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="300" height="250"><title>{token}</title><rect width="{20+i}" height="25" fill="lime"/><circle cx="25" cy="35" r="15"/></svg>',encoding="utf-8")
        elif kind=="rtf":p.write_text(r"{\rtf1\ansi\deff0{\fonttbl{\f0 Arial;}}\f0\fs20 "+token+(r"\par Sample report."*(i+5))+"}",encoding="ascii")
        elif kind=="docx":
            doc=Document();doc.add_heading(token,0);doc.add_paragraph("Test data only. "*i);doc.save(p)
        elif kind=="xlsx":
            w=Workbook();s=w.active;s.append(["fixture","units"]);[s.append([token,j]) for j in range(5+i)];w.save(p)
        elif kind=="zip":
            with zipfile.ZipFile(p,"w",zipfile.ZIP_DEFLATED) as z:z.writestr(token+".txt","synthetic record\n"*(5+i))
        elif kind=="xml":p.write_text('<?xml version="1.0" encoding="UTF-8"?><records>'+''.join(f'<row id="{j}">{token}</row>' for j in range(i+3))+'</records>',encoding="utf-8")
        record(p,kind,"ordinary_holdout",i>=10)
# Ambiguous/unsupported controls deliberately excluded from detection sensitivity denominator.
for i in range(8):
    p=D/f"random-{i}.bin";p.write_bytes(rng.randbytes(25+i*49));record(p,"unknown","uncertain_control",None)
    p=D/f"truncated-{i}.pdf";p.write_bytes(b"%PDF-1.4\n"+rng.randbytes(9+i*7));record(p,"malformed_pdf","uncertain_control",None)
    p=D/f"empty-{i}.txt";p.write_bytes(b"");record(p,"empty","uncertain_control",None)
# 4 independent variants each: blank/text/image/mixed, plus 4 encrypted and 4 malformed.
for kind in ["blank","text","image","mixed","encrypted","malformed"]:
    for i in range(4):
        p=D/f"route-{kind}-{i}.pdf"
        expected=[]
        if kind=="encrypted":
            w=PdfWriter();w.add_blank_page(width=300,height=400);w.encrypt("synthetic");w.write(p);expected=None
        elif kind=="malformed":p.write_bytes(b"%PDF-1.4\n"+bytes([65+i])*60);expected=None
        else:
            c=canvas.Canvas(str(p),pagesize=(300+i*17,400))
            pages=["blank"] if kind=="blank" else ["text","text"] if kind=="text" else ["image","image"] if kind=="image" else (["text","image"] if i%2==0 else ["image","text"])
            for j,k in enumerate(pages,1):
                if k=="text":c.drawString(10,360,"Synthetic report "+str(i)+" / "+str(j))
                elif k=="image":c.drawImage(ImageReader(image(i+j)),10,30,width=120,height=120);expected.append(j)
                c.showPage()
            c.save()
        record(p,"pdf","pdf_routing",None);truth[-1]["expected_ocr"]=expected;truth[-1]["route_kind"]=kind
(ROOT/"holdout-truth.json").write_text(json.dumps(truth,indent=2)+"\n",encoding="utf-8")
print(len(truth),"total",sum(x["group"]=="ordinary_holdout" for x in truth),"ordinary independently generated; 24 uncertain and 24 PDF routing")
