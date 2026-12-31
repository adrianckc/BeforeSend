import os,time,statistics,json
from pathlib import Path
from magika import Magika
from advice import *
p=[Path("holdout")/x["file"] for x in json.loads(Path("holdout-truth.json").read_bytes()) if x["group"]=="ordinary_holdout"][::13]
p=[x.resolve() for x in p][:25]
exe=Path(os.environ["LAB_BEFORESEND"]);digest=os.environ["LAB_BEFORESEND_SHA"];raw=[x.read_bytes() for x in p]
c=Magika();c.identify_bytes(raw[0]);a=[];b=[]
for i in range(5):
 t=time.perf_counter();baseline(exe,p,digest,raw);a.append((time.perf_counter()-t)*1000)
 t=time.perf_counter();run(exe,digest,p,c);b.append((time.perf_counter()-t)*1000)
r={"files":len(p),"baseline_median_ms":round(statistics.median(a),2),"with_advisory_median_ms":round(statistics.median(b),2),"baseline_runs_ms":a,"advisory_runs_ms":b,"scope":"local verified executable hash + scan; advisory additionally reads/rehashes and runs classifier; warm classifier"}
Path("benchmark.json").write_text(json.dumps(r,indent=2)+"\n")
print(json.dumps(r))
