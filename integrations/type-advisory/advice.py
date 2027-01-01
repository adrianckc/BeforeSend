"""Opt-in BeforeSend v1.0.0 type advisory. No cleanup, parser routing, or cloud."""
import argparse, hashlib, json, math, subprocess, sys
from pathlib import Path
MAX_FILE=8*1024*1024
MAX_BATCH=50
MAX_TOTAL=64*1024*1024
THRESHOLD=.95
GENERIC={"unknown","unknown_binary","generic","generic_text","txt","text","empty","undefined","binary","directory"}
def sha(b):return hashlib.sha256(b).hexdigest()
def require(ok,msg):
    if not ok:raise ValueError(msg)
def read(p,cap=MAX_FILE):
    require(p.is_file() and not p.is_symlink(),"regular local file required")
    with p.open("rb") as f:data=f.read(cap+1)
    require(len(data)<=cap,"file exceeds advisory size cap; run existing BeforeSend directly")
    return data
def hint(label,score,exts,suffix):
    if (type(label) is not str or label.lower() in GENERIC or type(score) not in (int,float)
      or not math.isfinite(score) or not THRESHOLD<=score<=1 or not exts):
        return False
    allowed={e.lower().lstrip(".") for e in exts if isinstance(e,str) and e.isascii() and e.isalnum()}
    return bool(allowed and suffix.lower().lstrip(".") not in allowed)
def baseline_warning(report):
    return any("extension" in x.lower() and ("match" in x.lower() or "signature" in x.lower()) for x in report.get("limitations",[]) if isinstance(x,str))
def baseline(exe,paths,expected_sha,raw):
    require(sha(read(exe,64*1024*1024))==expected_sha.lower(),"BeforeSend executable digest mismatch")
    cmd=[str(exe),"scan",*map(str,paths)]
    require(len(subprocess.list2cmdline(cmd))<=24000,"too many/long paths")
    run=subprocess.run(cmd,capture_output=True,timeout=45,check=False)
    require(run.returncode in {0,2},"BeforeSend scan failed")
    require(len(run.stdout)<=MAX_TOTAL,"baseline report limit")
    rr=json.loads(run.stdout)
    require(isinstance(rr,list) and len(rr)==len(paths),"unexpected baseline count")
    mapped={}
    for row in rr:
        r=row["report"];k=r["file"]
        require(k not in mapped,"duplicate report name")
        mapped[k]=row
    for p,b in zip(paths,raw):
        require(p.name in mapped and mapped[p.name]["report"]["sha256"]==sha(b),"baseline report source digest mismatch")
    return mapped
def run(exe,expected_sha,paths,classifier):
    paths=[p.resolve(strict=True) for p in paths]
    require(1<=len(paths)<=MAX_BATCH and len(set(paths))==len(paths),"batch size or duplicated input")
    require(len({p.name.casefold() for p in paths})==len(paths),"duplicate file basenames; scan separately")
    raw=[];size=0
    for p in paths:
        b=read(p);size+=len(b);require(size<=MAX_TOTAL,"aggregate limit");raw.append(b)
    base=baseline(exe.resolve(strict=True),paths,expected_sha,raw)
    output=[]
    for i,(p,b) in enumerate(zip(paths,raw),1):
        row=base[p.name];r=row["report"]; status=row["status"]
        # Additional advisory never changes native status or enables cleaning.
        base_warn=baseline_warning(r)
        try:
            ans=classifier.identify_bytes(b)
            label=str(ans.output.label);score=float(ans.score);exts=list(ans.output.extensions)
            advisory=hint(label,score,exts,p.suffix)
            error=None
        except Exception as ex:
            label=None;score=None;exts=[];advisory=False;error=type(ex).__name__
        output.append({"index":i,"native_status":status,"native_format":r["format"],"native_extension_warning":base_warn,"classifier_label":label,"classifier_score":score,"classifier_extensions":exts,"extension_advisory":advisory,"combined_warning":base_warn or advisory,"classifier_error":error,"safety":"unchanged; this does not verify privacy, content type or safety"})
    require(all(read(p)==b for p,b in zip(paths,raw)),"source changed during processing")
    return output
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--beforesend",type=Path,required=True);p.add_argument("--beforesend-sha256",required=True)
    p.add_argument("files",type=Path,nargs="+")
    a=p.parse_args()
    try:
        from magika import Magika
        print(json.dumps(run(a.beforesend,a.beforesend_sha256,a.files,Magika()),indent=2))
        return 0
    except (ValueError,OSError,ImportError,KeyError,TypeError,subprocess.SubprocessError) as ex:
        print("Advisory unavailable. Use existing BeforeSend: "+type(ex).__name__,file=sys.stderr)
        return 2
if __name__=="__main__":raise SystemExit(main())
