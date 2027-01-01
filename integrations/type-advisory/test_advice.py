import json,os,math,tempfile,unittest
from pathlib import Path
from magika import Magika
from advice import *
ROOT=Path(__file__).resolve().parent
F=ROOT/"holdout"
EXE=Path(os.environ["LAB_BEFORESEND"])
DIG=os.environ["LAB_BEFORESEND_SHA"]
class Broken:
    def identify_bytes(self,b):raise RuntimeError("synthetic failure")
class Advisory(unittest.TestCase):
    def test_expected_hint(self):self.assertTrue(hint("png",.95,["png"],".pdf"))
    def test_exact_ext(self):self.assertFalse(hint("png",.99,["png"],".PNG"))
    def test_low_confidence(self):self.assertFalse(hint("html",.94999,["html"],".pdf"))
    def test_generic(self):self.assertFalse(hint("txt",1.0,["txt"],".pdf"))
    def test_unknown(self):self.assertFalse(hint("unknown",1.0,["bin"],".pdf"))
    def test_empty(self):self.assertFalse(hint("empty",1.0,["txt"],".pdf"))
    def test_nan(self):self.assertFalse(hint("png",math.nan,["png"],".pdf"))
    def test_above_one(self):self.assertFalse(hint("png",1.1,["png"],".pdf"))
    def test_invalid_extension(self):self.assertFalse(hint("png",1.0,["<script>"],".pdf"))
    def test_no_extension_list(self):self.assertFalse(hint("png",1.,[],".pdf"))
    def test_missing_file(self):
        with self.assertRaises(FileNotFoundError):run(EXE,DIG,[F/"nonexistent.pdf"],Magika())
    def test_wrong_hash(self):
        with self.assertRaises(ValueError):run(EXE,"0"*64,[F/"png-00.png"],Magika())
    def test_fallback_and_status_parity(self):
        paths=[F/"png-10.pdf",F/"docx-00.docx",F/"truncated-1.pdf"]
        raw=[p.read_bytes() for p in paths]
        base=baseline(EXE,paths,DIG,raw)
        rr=run(EXE,DIG,paths,Broken())
        self.assertEqual([x["native_status"] for x in rr],[base[p.name]["status"] for p in paths])
        self.assertTrue(all(x["classifier_error"]=="RuntimeError" and not x["extension_advisory"] for x in rr))
        self.assertTrue(rr[0]["combined_warning"])
        self.assertEqual([p.read_bytes() for p in paths],raw)
    def test_baseline_parity_on_real_run(self):
        paths=[F/"png-00.png",F/"json-10.pdf",F/"truncated-1.pdf"]
        raw=[p.read_bytes() for p in paths];base=baseline(EXE,paths,DIG,raw)
        rr=run(EXE,DIG,paths,Magika())
        self.assertEqual([x["native_status"] for x in rr],[base[p.name]["status"] for p in paths])
        self.assertEqual([x["extension_advisory"] for x in rr],[False,True,False])
        self.assertEqual([p.read_bytes() for p in paths],raw)
        self.assertFalse(any("file" in x or "path" in x or "sha256" in x for x in rr))
    def test_size_cap(self):
        with tempfile.TemporaryDirectory() as t:
            p=Path(t)/"large.bin"
            with p.open("wb") as f:f.truncate(MAX_FILE+1)
            with self.assertRaises(ValueError):run(EXE,DIG,[p],Magika())
    def test_duplicate_input(self):
        p=F/"png-00.png"
        with self.assertRaises(ValueError):run(EXE,DIG,[p,p],Magika())
    def test_batch_cap(self):
        with self.assertRaises(ValueError):run(EXE,DIG,list(F.iterdir())[:51],Magika())
    def test_exact_holdout_gate(self):
        j=json.loads((ROOT/"holdout-summary.json").read_bytes())
        self.assertEqual(j["ordinary_holdout"],320)
        self.assertEqual(j["combined"],dict(tp=160,fp=0,fn=0,tn=160))
        self.assertTrue(j["source_hashes_unchanged"])
    def test_pdf_gate_not_met(self):
        j=json.loads((ROOT/"holdout-summary.json").read_bytes())
        self.assertEqual(j["pdf_match_by_kind"]["blank"],0)
        self.assertEqual(j["pdf_match_by_kind"]["mixed"],0)
if __name__=="__main__":unittest.main(verbosity=2)
