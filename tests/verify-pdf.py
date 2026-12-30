"""Synthetic compressed, encrypted, malformed and page-limited PDFs."""
from pathlib import Path
import os, sys, subprocess, tempfile, json, pypdf
from reportlab.pdfgen import canvas
from pypdf import PdfWriter
exe = Path('target') / sys.argv[1] / 'beforesend'
packages = Path(os.environ.get("BEFORESEND_TEST_PDF_PACKAGES", str(Path(pypdf.__file__).parent.parent))).resolve()
with tempfile.TemporaryDirectory(dir='.local') as folder:
    p = Path(folder) / 'sample.pdf'
    def check(limit, email=False, runtime=str(Path(sys.executable).resolve()), package_dir=packages):
        before = p.read_bytes()
        result = subprocess.run([exe,'pdf-text',runtime,package_dir,p],capture_output=True)
        assert result.returncode == 2 and p.read_bytes()==before, result.stderr
        assert b'demo@example.invalid' not in result.stdout
        row, = json.loads(result.stdout)
        assert row['status']=='partial'
        r = row['report']
        assert limit in str(r['limitations']), r
        assert ('possible_email' in str(r['findings'])) == email
    c=canvas.Canvas(str(p),pageCompression=1)
    c.drawString(60,700,'demo@example.invalid')
    c.save()
    assert b'demo@example.invalid' not in p.read_bytes()
    check('pypdf text',True)
    check('absolute',runtime='python')
    if os.name != 'nt':
        # User explicitly supplies the real executable. A typical POSIX venv
        # symlink is deliberately refused by the product's local-path guard.
        alias = Path(folder).resolve() / 'linked-python'
        alias.symlink_to(Path(sys.executable).resolve())
        check('absolute', runtime=alias)
    # Version metadata is checked before any package code is imported.
    old = Path(folder).resolve() / 'old'
    (old / 'pypdf-6.10.2.dist-info').mkdir(parents=True)
    (old / 'pypdf-6.10.2.dist-info' / 'METADATA').write_text(
        'Name: pypdf\nVersion: 6.10.2\n', encoding='utf-8')
    (old / 'pypdf').mkdir()
    (old / 'pypdf' / '__init__.py').write_text('raise RuntimeError("must not import old version")', encoding='utf-8')
    check('requires the reviewed pypdf 7.4.2', package_dir=old)
    absent = Path(folder).resolve() / 'absent'
    absent.mkdir()
    check('requires the reviewed pypdf 7.4.2', package_dir=absent)
    writer=PdfWriter()
    for _ in range(33):
        writer.add_blank_page(width=200,height=200)
    writer.write(p)
    check('resource limit')
    writer.encrypt('synthetic')
    writer.write(p)
    check('Encrypted PDF')
    p.write_bytes(b'%PDF-broken')
    check('malformed')
    print('PDF helper:', 7 if os.name=='nt' else 8, 'partial cases passed')
