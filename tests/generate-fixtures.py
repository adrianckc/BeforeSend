"""Synthetic end-to-end fixtures only; requires Pillow, openpyxl, python-docx."""
import hashlib, json, subprocess, zipfile
from pathlib import Path
from PIL import Image, ExifTags
from PIL.PngImagePlugin import PngInfo
from docx import Document
from openpyxl import Workbook
root=Path(__file__).resolve().parents[1]
dest=root/'.local'/'real-fixtures'
dest.mkdir(parents=True,exist_ok=True)
image=Image.new("RGB",(8,8),(34,105,93))
exif=Image.Exif()
exif[ExifTags.Base.Make]='SYNTHETIC CAMERA'
exif[ExifTags.Base.Model]='DEMO ONLY'
# Fictional sample coordinates, not an actual user's location.
exif[ExifTags.IFD.GPSInfo]={1:'N',2:(0.0,0.0,0.0),3:'E',4:(0.0,0.0,0.0)}
image.save(dest/'sample.jpg',exif=exif)
meta=PngInfo();meta.add_text("Author","DEMO ONLY")
image.save(dest/'sample.png',pnginfo=meta,exif=exif)
wb=Workbook();wb.active.title='Public'
private=wb.create_sheet('Hidden example');private.sheet_state='veryHidden';private['A1']='SYNTHETIC'
wb.active['A1']='DEMO ONLY';wb.active.row_dimensions[1].hidden=True;wb.properties.creator='SYNTHETIC'
wb.save(dest/'sample.xlsx')
doc=Document();doc.add_paragraph('Fictional public sample.');doc.core_properties.author='SYNTHETIC';doc.save(dest/'sample.docx')
image.save(dest/'sample.pdf',author='SYNTHETIC')
with zipfile.ZipFile(dest/'sample.zip','w',zipfile.ZIP_DEFLATED) as z:
    z.writestr('.env','api_key=DEMO_NEVER_A_REAL_CREDENTIAL')
    z.write(dest/'sample.xlsx','sample.xlsx')
files=list(sorted(dest.glob('sample.*')))
hashes={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
proc=subprocess.run([str(root/'target/release/beforesend.exe'),'scan',*map(str,files)],capture_output=True,text=True,encoding='utf8')
assert proc.returncode==2,proc.stderr
rows=json.loads(proc.stdout)
expected={'sample.docx':{'office_author'},'sample.jpg':{'gps','exif_identity','jpeg_app1'},'sample.png':{'png_exif','gps','png_text'},'sample.pdf':{'pdf_metadata_hint'},'sample.xlsx':{'excel_hidden_sheet','excel_hidden_cells','office_author'},'sample.zip':{'sensitive_filename','possible_secret','excel_hidden_sheet'}}
for row in rows:
    r=row['report'];assert expected[r['file']] <= {f['code'] for f in r['findings']},r
    assert row['status']=='partial',row
    assert r['sha256']==hashes[r['file']]
assert hashes=={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
assert 'DEMO_NEVER_A_REAL_CREDENTIAL' not in proc.stdout
print('Six generated standard-format files, expected findings matched, all hashes unchanged, detected credential value absent.')
