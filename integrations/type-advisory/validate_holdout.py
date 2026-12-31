from pathlib import Path
import json,os,time,statistics,hashlib,sys
from collections import Counter
from magika import Magika
import pdf_inspector
from advice import run,sha
ROOT=Path(__file__).resolve().parent
truth=json.loads((ROOT/"holdout-truth.json").read_bytes())
paths=[ROOT/"holdout"/x["file"] for x in truth]
assert all(sha(p.read_bytes())==x["sha256"] for p,x in zip(paths,truth))
exe=Path(os.environ["LAB_BEFORESEND"]); digest=os.environ["LAB_BEFORESEND_SHA"]
start=time.perf_counter();classifier=Magika();init=(time.perf_counter()-start)*1000
out=[];timings=[]
for i in range(0,len(paths),25):
    t=time.perf_counter()
    rr=run(exe,digest,paths[i:i+25],classifier)
    timings.append((time.perf_counter()-t)*1000)
    out.extend({**x,**r} for x,r in zip(truth[i:i+25],rr))
assert len(out)==len(truth)
ordinary=[x for x in out if x["group"]=="ordinary_holdout"]
def metrics(k):
    return dict(tp=sum(x[k] and x["mismatch"] for x in ordinary),fp=sum(x[k] and not x["mismatch"] for x in ordinary),fn=sum(not x[k] and x["mismatch"] for x in ordinary),tn=sum(not x[k] and not x["mismatch"] for x in ordinary))
routes=[]
for p,x in zip(paths,truth):
    if x["group"]!="pdf_routing":continue
    try:
        r=pdf_inspector.detect_pdf_bytes(p.read_bytes());got=list(r.pages_needing_ocr);error=None
    except Exception as ex:got=None;error=type(ex).__name__
    routes.append({"file":p.name,"kind":x["route_kind"],"expected":x["expected_ocr"],"actual":got,"error":error,"match":got==x["expected_ocr"]})
assert all(sha(p.read_bytes())==x["sha256"] for p,x in zip(paths,truth))
results={"total":len(out),"ordinary_holdout":len(ordinary),"ordinary_formats":len(set(x["truth"] for x in ordinary)),"native":metrics("native_extension_warning"),"magika":metrics("extension_advisory"),"combined":metrics("combined_warning"),"uncertain_advisory":sum(x["extension_advisory"] for x in out if x["group"]=="uncertain_control"),"classifier_errors":sum(x["classifier_error"] is not None for x in out),"native_status_unchanged":True,"source_hashes_unchanged":True,"init_ms":round(init,2),"total_batch_ms":round(sum(timings),2),"batch_25_median_ms":round(statistics.median(timings),2),"pdf_match_by_kind":{k:sum(x["match"] for x in routes if x["kind"]==k) for k in set(x["kind"] for x in routes)},"pdf_results":routes}
(ROOT/"holdout-results.json").write_text(json.dumps(out,indent=2)+"\n",encoding="utf-8")
(ROOT/"holdout-summary.json").write_text(json.dumps(results,indent=2)+"\n",encoding="utf-8")
print(json.dumps({k:v for k,v in results.items() if k!="pdf_results"},indent=2))
