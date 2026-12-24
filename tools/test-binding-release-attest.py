#!/usr/bin/env python3
"""Offline policy regressions, no network/credential/signature or installer execution."""
import hashlib
import io
import json
from pathlib import Path
import struct
import subprocess
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]
yaml = (ROOT / ".github/workflows/release-binding-attest.yml").read_text()
body = yaml.split("          python3 - <<'PY'\n",1)[1].split("\n          PY\n",1)[0]
scope = {"__name__":"signer_fixture"}
exec(compile("\n".join(line[10:] for line in body.split("\n")), "<checked workflow>", "exec"),scope)

def digest(b):
    return hashlib.sha256(b).hexdigest()

def compress(b):
    return subprocess.run(["zstd","-q","-c"],input=b,stdout=subprocess.PIPE,check=True).stdout

def package(case, pe, traversal=False):
    name = case[3].encode() if not traversal else b"../foreign"
    data = compress(struct.pack("<H",len(name))+name+struct.pack("<Q",len(pe))+pe)
    m=json.dumps({"id":case[1],"version":"1.0.0","exe":case[3],"arp":case[4]}).encode()
    return b"MZ"+data+m+struct.pack("<QI",len(data),len(m))+hashlib.sha256(data+m).digest()+b"NATIVE\x01\0"

class Policy(unittest.TestCase):
    def setUp(self):
        self.repo="native-rs/clip"
        self.case=scope["CASES"][self.repo]
        self.commit="a"*40
        self.pe=b"MZ deliberately synthetic fixture, not executable"
        self.pkg=package(self.case,self.pe)
        self.p={"family":"native-setup","asset_name":"Clip-Preview-Setup-1.0.0-x64.exe",
                "asset_bytes":len(self.pkg),"asset_sha256":digest(self.pkg),"installed_exe":"Buffer.exe",
                "installed_exe_bytes":len(self.pe),"installed_exe_sha256":digest(self.pe),
                "arp_identity":self.case[4],"windows_run_id":17}
        self.doc={"schema":"native.binding-evidence.v1","repository_id":self.case[0],"component":self.case[1],
                  "tag":"v1.0.0","source_commit":self.commit,"sdk_rev":"b"*40,"bridge_rev":"c"*40,
                  "scenario":"clean","platform":"windows-x64","hostArch":"X64","hostOS":"Windows Server 2025",
                  "packages":[self.p]}
        self.env={"GITHUB_REPOSITORY":self.repo,"GITHUB_REPOSITORY_ID":str(self.case[0]),
                  "GITHUB_REPOSITORY_OWNER_ID":"367345899","GITHUB_EVENT_NAME":"push",
                  "GITHUB_REF":"refs/heads/main","GITHUB_WORKFLOW_REF":self.repo+"/.github/workflows/windows.yml@refs/heads/main",
                  "RUNNER_ENVIRONMENT":"github-hosted","GITHUB_SHA":self.commit,"GITHUB_RUN_ID":"17","GITHUB_RUN_ATTEMPT":"1"}
    def zipped(self,raw=None,extra=False):
        f=io.BytesIO()
        with zipfile.ZipFile(f,"w") as z:
            z.writestr(self.case[9],json.dumps(self.doc).encode() if raw is None else raw)
            if extra:z.writestr("extra.json","{}")
        return f.getvalue()
    def test_exact(self):
        scope["identity"](self.env)
        doc,p=scope["evidence"](self.zipped(),self.case,self.commit,17)
        scope["extract_payload"](self.pkg,self.case,p,doc["tag"])
    def test_context_switch(self):
        for k,v in (("GITHUB_REPOSITORY_ID","42"),("GITHUB_REPOSITORY_OWNER_ID","42"),
                    ("GITHUB_EVENT_NAME","pull_request"),("GITHUB_REF","refs/tags/v1"),
                    ("GITHUB_WORKFLOW_REF",self.repo+"/.github/workflows/other.yml@refs/heads/main"),
                    ("RUNNER_ENVIRONMENT","self-hosted"),("GITHUB_SHA","main")):
            with self.subTest(k=k),self.assertRaises(ValueError):
                scope["identity"](dict(self.env,**{k:v}))
    def test_evidence_switch(self):
        for k,v in (("repository_id",2),("source_commit","d"*40),("tag","v1.0.0-alpha"),
                    ("scenario","upgrade-current"),("platform","windows-arm64")):
            with self.subTest(k=k):
                saved=self.doc[k]; self.doc[k]=v
                with self.assertRaises((ValueError,TypeError)):
                    scope["evidence"](self.zipped(),self.case,self.commit,17)
                self.doc[k]=saved
        for k,v in (("family","inno"),("asset_name","else.exe"),("windows_run_id",99),
                    ("installed_exe_sha256","x"*64)):
            with self.subTest(k=k):
                saved=self.p[k]; self.p[k]=v
                with self.assertRaises((ValueError,TypeError)):
                    scope["evidence"](self.zipped(),self.case,self.commit,17)
                self.p[k]=saved
    def test_archive_shape(self):
        with self.assertRaises(ValueError):
            scope["evidence"](self.zipped(extra=True),self.case,self.commit,17)
        with self.assertRaises(ValueError):
            scope["evidence"](self.zipped(raw=b'{"schema":"x","schema":"y"}'),self.case,self.commit,17)
    def test_payload_corrupt_or_other(self):
        for raw in (self.pkg[:-1],self.pkg[:-40]+b"0"+self.pkg[-39:],
                    package(self.case,b"MZ another"),package(self.case,self.pe,traversal=True)):
            with self.assertRaises((ValueError,UnicodeDecodeError)):
                scope["extract_payload"](raw,self.case,self.p,"v1.0.0")

if __name__=="__main__":
    unittest.main()
