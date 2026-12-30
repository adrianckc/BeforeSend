"""Independent pixel and metadata verification with generated files only (Pillow)."""
import hashlib, json, subprocess, tempfile
from pathlib import Path
from PIL import Image, ImageCms, ExifTags
from PIL.PngImagePlugin import PngInfo
root=Path(__file__).resolve().parents[1]
dest=Path(tempfile.mkdtemp(prefix="clean-copy-",dir=root/'.local'))
exe=root/'target/release/beforesend.exe'
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def clean(src,dst,ok=True):
    r=subprocess.run([str(exe),'clean-image',str(src),str(dst)],capture_output=True,text=True,encoding='utf8')
    assert (r.returncode==0)==ok,(src,r.stdout,r.stderr)
    return json.loads(r.stdout) if ok else r.stderr
def exif(orientation=1):
    e=Image.Exif()
    e[ExifTags.Base.Make]='SYNTHETIC'
    e[ExifTags.Base.Model]='DEMO CAMERA'
    e[ExifTags.Base.Orientation]=orientation
    e[ExifTags.IFD.GPSInfo]={1:'N',2:(0.,0.,0.),3:'E',4:(0.,0.,0.)}
    return e
im=Image.new('RGB',(32,24))
im.putdata([(x*7%256,x*17%256,x*23%256) for x in range(32*24)])
icc=ImageCms.ImageCmsProfile(ImageCms.createProfile('sRGB')).tobytes()
srcjpg=dest/'original.jpg';srcpng=dest/'original.png'
im.save(srcjpg,quality=92,exif=exif(),icc_profile=icc,comment=b"Synthetic comment")
meta=PngInfo();meta.add_text('Author','Synthetic person');meta.add_text('Compressed','Synthetic compressed text',zip=True);meta.add_itxt('Description','Synthetic note')
im.save(srcpng,exif=exif(),icc_profile=icc,pnginfo=meta)
for src in (srcjpg,srcpng):
    dst=src.with_name(src.stem+'.cleaned'+src.suffix)
    before=sha(src)
    with Image.open(src) as orig:
        pixels=orig.tobytes(); size=orig.size; mode=orig.mode
        assert orig.getexif().get_ifd(ExifTags.IFD.GPSInfo)
        assert orig.info.get('icc_profile')==icc
    record=clean(src,dst)
    assert sha(src)==before==record['source']['sha256']
    assert sha(dst)==record['output']['sha256']
    with Image.open(dst) as result:
        assert (result.mode,result.size,result.tobytes())==(mode,size,pixels)
        assert result.info.get('icc_profile')==icc
        assert not result.getexif()
        assert 'comment' not in result.info
        assert all(k not in result.info for k in ('Author','Compressed','Description'))
    assert record['output']['limitations']
    old=sha(dst);clean(src,dst,False);assert sha(dst)==old
    clean(src,src,False);assert sha(src)==before
    print(src.suffix,'pixel equality, ICC preserved, EXIF GPS/metadata absent, source unchanged, overwrite refused; removed',record['removed'])
rotated=dest/'rotated.jpg';im.save(rotated,exif=exif(6));o=dest/'rotated.cleaned.jpg';clean(rotated,o,False);assert not o.exists()
progressive=dest/'progressive.jpg';im.save(progressive,progressive=True,exif=exif());o=dest/'progressive.cleaned.jpg';clean(progressive,o,False);assert not o.exists()
bad=dest/'trailing.png';bad.write_bytes(srcpng.read_bytes()+b'unexpected');o=dest/'bad.cleaned.png';clean(bad,o,False);assert not o.exists()
print("Orientation, progressive JPEG and PNG trailing-data refusal independently verified.")

# Validate the actual output PNG's serialized chunk order and terminal boundary.
data=(dest/'original.cleaned.png').read_bytes()
assert data[:8]==bytes.fromhex('89504E470D0A1A0A')
pos=8; kinds=[]
while pos<len(data):
    length=int.from_bytes(data[pos:pos+4],'big');kind=data[pos+4:pos+8];kinds.append(kind)
    assert pos+12+length<=len(data);pos+=12+length
    if kind==b'IEND':break
assert pos==len(data) and kinds[-1]==b'IEND' and kinds.count(b'IEND')==1
assert set(kinds)<={b'IHDR',b'iCCP',b'IDAT',b'IEND'},kinds
# Fully transparent color is deliberately NOT modified by lossless metadata mode.
# It is separately flagged as unverified pixel content, not certified redacted.
rgba=Image.new('RGBA',(2,1));rgba.putdata([(123,45,67,0),(10,20,30,255)])
alpha=dest/'alpha.png';rgba.save(alpha,pnginfo=meta)
out=dest/'alpha.cleaned.png';record=clean(alpha,out)
assert any(f['code']=='png_transparency_hint' for f in record['output']['findings'])
with Image.open(out) as result: assert result.getpixel((0,0))==(123,45,67,0)
assert record['output']['limitations']
apng=dest/'animated.png';im.save(apng,save_all=True,append_images=[Image.new('RGB',im.size,(1,2,3))],duration=50,loop=0,pnginfo=meta)
out=dest/'animated.cleaned.png';clean(apng,out,False);assert not out.exists()
print("PNG terminal IEND/allowlist, transparency warning, unchanged hidden RGB, and APNG refusal verified.")
