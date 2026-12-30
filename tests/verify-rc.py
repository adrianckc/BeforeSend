"""Release CLI contract and local wall-clock sample. Synthetic files only."""
from pathlib import Path
import hashlib, json, statistics, subprocess, tempfile, time
from PIL import Image, PngImagePlugin
exe = Path('target/release/beforesend')
def run(rc, *args, stdin=b''):
    proc = subprocess.run([exe, *args], capture_output=True, input=stdin, timeout=30)
    assert proc.returncode == rc, (rc,proc.returncode,proc.stderr)
    return proc

with tempfile.TemporaryDirectory(dir='.local') as d:
    root=Path(d)
    dest=root/'out'
    dest.mkdir()
    image=Image.new('RGB',(90,50),(20,50,90))
    info=PngImagePlugin.PngInfo()
    info.add_text('Author','Synthetic')
    src=root/'source.png'
    image.save(src,pnginfo=info)
    pdf=root/'unsupported.pdf'
    pdf.write_bytes(b'%PDF-1.4')
    before=src.read_bytes()
    run(1,'clean-batch',dest)
    run(1,'scan',*[src]*51)
    run(1,'clean-batch',dest,*[src]*51)
    run(1,'unknown')
    run(1,'mask',src,root/'spoof.jpg','1,2,3,4')
    assert not (root/'spoof.jpg').exists()
    mixed=run(1,'clean-batch',dest,src,src,pdf)
    assert b'Copy 3/3' in mixed.stderr
    items=json.loads(mixed.stdout)
    assert [i['outcome'] for i in items]==['copied_partial','collision','unsupported']
    output=dest/'source.cleaned.png'
    assert hashlib.sha256(output.read_bytes()).hexdigest()==items[0]['output']['sha256']
    with Image.open(output) as copy:
        assert copy.tobytes()==image.tobytes() and not copy.info
    cancelled=json.loads(run(1,'clean-batch',root,*[src]*50,stdin=b'q\n').stdout)
    assert len(cancelled)==50 and all(i['outcome']=='cancelled' for i in cancelled)
    assert not (root/'source.cleaned.png').exists()
    assert json.loads(run(0,'clean-batch',root,src).stdout)[0]['outcome']=='copied_partial'
    assert before==src.read_bytes()
    print('Batch exits, progress, collision, skipped formats, q cancellation, digest and selected output OK')

    jpg=root/'synthetic.jpg'
    image.save(jpg)
    original=jpg.read_bytes()
    masked=root/'masked.png'
    run(0,'mask',jpg,masked,'0,0,20,20')
    with Image.open(masked) as result, Image.open(jpg) as source:
        assert result.crop((0,0,20,20)).getbbox() is None
        assert result.getpixel((60,20))==source.getpixel((60,20))
    assert original==jpg.read_bytes()
    large=root/'too-large.png'
    Image.new('RGB',(3000,3000)).save(large)
    run(1,'mask',large,root/'refused.png','1,1,10,10')
    assert not (root/'refused.png').exists()
    print('JPEG masking and 9 MP quota OK')

    text=root/'sample.txt'
    text.write_bytes(b'ordinary sample\n'*65536)
    assert text.stat().st_size==1048576
    for label,rc,paths in [('1 MiB UTF-8',0,[text]),('50 PNG',2,[src]*50)]:
        samples=[]
        for _ in range(5):
            t=time.perf_counter()
            result=run(rc,'scan-summary',*paths)
            samples.append(round((time.perf_counter()-t)*1000,2))
            assert json.loads(result.stdout)['report_count']==len(paths)
        print(label,'milliseconds',samples,'median',statistics.median(samples))
