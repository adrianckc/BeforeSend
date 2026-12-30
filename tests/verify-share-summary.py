"""Independent release CLI comparison using only synthetic inputs."""
import hashlib, json, subprocess, tempfile, zipfile
from pathlib import Path
root=Path.cwd()
exe=root/'target/release/beforesend.exe'
with tempfile.TemporaryDirectory(prefix='beforesend-summary-') as d:
    d=Path(d)
    a=d/'SYNTHETIC_PRIVATE_ACCOUNT.csv'
    b=d/'SYNTHETIC_PRIVATE_ARCHIVE.zip'
    c=d/'SYNTHETIC_NO_HINT.txt'
    a.write_text('demo@example.invalid,4111111111111111\n',encoding='utf8')
    with zipfile.ZipFile(b,'x',compression=zipfile.ZIP_DEFLATED) as z:
        z.writestr('SYNTHETIC_PRIVATE_FOLDER/password.txt','password=DEMO_ONLY_12345')
    c.write_text('A normal sample, invalid card 4111111111111112.',encoding='utf8')
    paths=[a,b,c]
    hashes=[hashlib.sha256(p.read_bytes()).hexdigest() for p in paths]
    def run(mode,*p):
        result=subprocess.run([str(exe),mode,*map(str,p)],capture_output=True,text=True,encoding='utf8')
        return result.returncode,json.loads(result.stdout)
    rc,detailed=run('scan',*paths)
    rc2,summary=run('scan-summary',*paths)
    assert rc==rc2==2
    expected={'schema':'beforesend.share-summary.v1','report_count':3,'reports_with_findings':2,'reports_with_high_findings':2,'reports_with_coverage_limits':1,'reports_no_configured_findings_or_reported_limits':1,'finding_count':3,'high_finding_count':2,'findings_by_code':{'possible_email':1,'possible_payment_card':1,'possible_secret':1}}
    assert set(summary)==set(expected)|{'scope'}
    assert {k:summary[k] for k in expected}==expected,summary
    assert [x['status'] for x in detailed]==['review','partial','no_findings']
    assert [x['report']['sha256'] for x in detailed]==hashes
    raw=json.dumps(summary)
    for value in [*hashes,*(p.name for p in paths),'SYNTHETIC_PRIVATE_FOLDER','password.txt','demo@example.invalid','4111111111111111','DEMO_ONLY_12345']:
        assert value not in raw,value
    assert [hashlib.sha256(p.read_bytes()).hexdigest() for p in paths]==hashes
    assert run('scan-summary',c)[0]==0
    assert run('scan-summary',d/'missing.txt')[0]==2
print('Independent release CLI summary: exact 3-report expected counts, preserved exit codes, no dynamic identifiers, originals unchanged.')
