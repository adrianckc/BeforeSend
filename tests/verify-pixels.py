"""Test Windows OCR availability and independently decode masked outputs."""
import sys, tempfile, subprocess, hashlib, json
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, PngImagePlugin
exe = Path('target') / sys.argv[1] / 'beforesend.exe'
with tempfile.TemporaryDirectory(dir='.local') as d:
    src = Path(d)/'fixture.png'
    im=Image.new('RGBA',(950,220),'white')
    ImageDraw.Draw(im).text((30,50),'demo@example.invalid',fill='black',font=ImageFont.truetype('arial.ttf',68))
    im.putpixel((0,0),(1,2,3,0))
    im.putpixel((1,0),(255,0,0,128))
    meta=PngImagePlugin.PngInfo()
    meta.add_text('Author','Demo')
    exif=Image.Exif()
    exif[271]='SYNTHETIC'
    im.save(src,exif=exif,pnginfo=meta)
    before=src.read_bytes()
    ocr=subprocess.run([exe,'ocr',src],capture_output=True)
    assert ocr.returncode==2 and b'demo@example.invalid' not in ocr.stdout
    r=json.loads(ocr.stdout)[0]['report']
    print('OCR',r['limitations'],[(f['code'],f['location']) for f in r['findings']])
    assert any(f['code']=='possible_email' and f['location']=='Windows OCR' for f in r['findings']), 'Requires a compatible installed Windows OCR language for this positive fixture'
    dest=src.with_name('masked.png')
    def mask(*rects,ok=False):
        result=subprocess.run([exe,'mask',src,dest,*rects],capture_output=True)
        assert result.returncode==(0 if ok else 1),result.stderr
        assert src.read_bytes()==before
        if ok:
            data=json.loads(result.stdout)
            assert data['source']['sha256']==hashlib.sha256(before).hexdigest()
            assert data['output']['sha256']==hashlib.sha256(dest.read_bytes()).hexdigest()
            assert 'not certified' in data['scope']
    for bad in ['1,1,0,1','-1,0,1,1','949,0,2,1','4294967295,0,1,1','0,0,1','0,0,1,9999']:
        mask(bad)
        assert not dest.exists()
    mask('20,45,880,100','949,219,1,1',ok=True)
    old=dest.read_bytes()
    mask('0,0,1,1')
    assert dest.read_bytes()==old
    with Image.open(dest) as out:
        assert out.mode=='RGB' and not out.info and not out.getexif()
        assert out.getpixel((0,0))==(255,255,255)
        assert out.getpixel((1,0))==(255,127,127)
        assert out.crop((20,45,900,145)).getbbox() is None
        assert out.getpixel((949,219))==(0,0,0)
        assert out.getpixel((948,219))==(255,255,255)
    print('Independent mask pixels, alpha flatten, metadata, digest, collision and invalid rectangles passed')
