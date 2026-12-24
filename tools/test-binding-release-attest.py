#!/usr/bin/env python3
"""Offline policy regressions, no network/credential/signature or installer execution."""
import ast
import hashlib
import os
import sys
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

# Extract the exact seal transport helper without running the sealing job.
seal_block = yaml.split("  seal:\n",1)[1].split("          python3 - <<'PY'\n",1)[1].split("\n          PY\n",1)[0]
seal_defs = {"subprocess":subprocess,"re":__import__("re"),"json":json}
seal_tree = ast.parse("\n".join(line[10:] for line in seal_block.split("\n")))
wanted = {"require","pairs","parse","get"}
exec(compile(ast.Module(body=[node for node in seal_tree.body if isinstance(node,ast.FunctionDef) and node.name in wanted],type_ignores=[]),"<seal transport>","exec"),seal_defs)

def hosted_zip():
    """Fetch one actual same-run Actions ZIP with both production helpers, no authority."""
    aid = int(os.environ["ARTIFACT_ID"])
    assert aid > 0 and os.environ["GITHUB_REPOSITORY"] == "native-rs/sdk"
    base = f"repos/native-rs/sdk/actions/artifacts/{aid}"
    meta = scope["gh"](base)
    assert meta["id"] == aid and not meta["expired"]
    assert meta["workflow_run"]["id"] == int(os.environ["GITHUB_RUN_ID"])
    assert meta["name"] == "no-authority-zip-transport-attempt-"+os.environ["GITHUB_RUN_ATTEMPT"]
    assert 0 < meta["size_in_bytes"] <= 65536
    want = os.environ["ARTIFACT_DIGEST"].removeprefix("sha256:")
    assert meta["digest"] == "sha256:"+want
    for helper in (scope["gh"],seal_defs["get"]):
        raw = helper(base+"/zip",archive=True)
        assert len(raw) == meta["size_in_bytes"] and digest(raw) == want
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            assert z.namelist()==["transport-canary.json"]
            assert 0 < z.getinfo("transport-canary.json").file_size <= 8192
            assert z.read("transport-canary.json") == (ROOT/"transport-canary.json").read_bytes()
    print("Both exact API helpers retrieved same-run immutable Actions ZIP bytes",want)
    # Separate media selector: public release setup must remain octet-stream.
    route="repos/native-rs/clip/releases/assets/930576065"
    raw=scope["gh"](route,binary=True)
    assert len(raw) == 6539832 and digest(raw) == "6b5907614214c48703419ef323d35b69eed9b9fa6f063e785ba6ab597524dd73"
    print("Exact public release binary selector passed")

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
    def stage(self, mutate=None, extra=None, badside=False, symlink=False):
        native=self.p["asset_name"]
        side=(self.p["asset_sha256"]+"  "+native+"\n").encode()
        other="Clip-Setup-1.0.0.exe"
        rows=[dict(id=i,name=n,size=len(b),digest="sha256:"+digest(b),state="uploaded")
              for i,(n,b) in enumerate([(native,self.pkg),(native+".sha256",side),(other,b"other"),(other+".sha256",b"other side")],1)]
        r={"commit":self.commit,"tag":"v1.0.0","run":17,"attempt":1,"release_id":3,
           "previous_id":2,"previous_tag":"v0.9.9","assets":rows}
        envelope={"schema":"native.binding-stage.v1","repository_id":self.case[0],"component":self.case[1],"receipt":r}
        if mutate: mutate(envelope)
        raw=json.dumps(envelope).encode()
        f=io.BytesIO()
        with zipfile.ZipFile(f,"w") as z:
            z.writestr("native.binding-stage.v1.json",raw)
            if symlink:
                i=zipfile.ZipInfo(native);i.create_system=3;i.external_attr=0o120777<<16
                z.writestr(i,self.pkg)
            else: z.writestr(native,self.pkg)
            z.writestr(native+".sha256",side+b"x" if badside else side)
            if extra:z.writestr(extra,b"x")
        return f.getvalue(),raw
    def test_stage_exact_and_refusals(self):
        raw,receipt=self.stage()
        r,asset,installer,rs=scope["stage_open"](raw,self.case,self.commit,17,1,self.doc,self.p)
        self.assertEqual(installer,self.pkg);self.assertEqual(rs,digest(receipt))
        self.assertTrue(scope["latest_matches"]({"id":2,"tag_name":"v0.9.9","draft":False,"prerelease":False},r))
        self.assertFalse(scope["latest_matches"]({"id":5,"tag_name":"v1.0.1","draft":False,"prerelease":False},r))
        for kw in ({"mutate":lambda e:e.update(repository_id=2)},{"mutate":lambda e:e["receipt"].update(attempt=2)},
                   {"mutate":lambda e:e["receipt"].update(previous_id=3)},{"mutate":lambda e:e["receipt"]["assets"][0].update(digest="sha256:"+"a"*64)},
                   {"mutate":lambda e:e["receipt"]["assets"][0].update(id=2)},{"extra":"../foreign.exe"}, {"badside":True},{"symlink":True}):
            with self.subTest(kw=kw),self.assertRaises(ValueError):
                bad,_=self.stage(**kw)
                scope["stage_open"](bad,self.case,self.commit,17,1,self.doc,self.p)
    def test_stage_origin_switch(self):
        from unittest.mock import patch
        raw,_=self.stage()
        job={"name":"prepare-draft","conclusion":"success","head_sha":self.commit,"run_id":17,"run_attempt":1,"id":2,
             "started_at":"2026-01-01T00:00:00Z","completed_at":"2026-01-01T00:00:02Z","labels":["ubuntu-latest"]}
        a={"name":"native-binding-stage-attempt-1","expired":False,"id":7,"size_in_bytes":len(raw),"digest":"sha256:"+digest(raw),
           "created_at":"2026-01-01T00:00:01Z","workflow_run":{"id":17,"head_sha":self.commit,"repository_id":self.case[0],
                   "head_repository_id":self.case[0],"head_branch":"main"}}
        with patch.dict(scope,gh=lambda *args,**kw:raw):
            self.assertEqual(scope["stage_origin"]("repos/"+self.repo,self.case,self.commit,17,1,[job],[a]),(job,a,raw))
            for row,key,v in [(job,"run_attempt",2),(job,"name","untrusted"),(job,"conclusion","failure"),(a,"digest","sha256:"+"a"*64),
                              (a,"name","native-binding-stage-attempt-2"),(a["workflow_run"],"head_branch","other")]:
                old=row[key];row[key]=v
                with self.assertRaises(ValueError):
                    scope["stage_origin"]("repos/"+self.repo,self.case,self.commit,17,1,[job],[a])
                row[key]=old
    def test_artifact_zip_media(self):
        from unittest.mock import patch
        route="repos/native-rs/sdk/actions/artifacts/123/zip"
        expected=["gh","api","-H","Accept: application/vnd.github+json",route]
        raw=b"PK synthetic fixture"
        for helper in (scope["gh"],seal_defs["get"]):
            with patch.object(subprocess,"run") as process:
                process.return_value.stdout=raw
                self.assertEqual(helper(route,archive=True),raw)
                self.assertEqual(process.call_args.args[0],expected)
                with self.assertRaises(ValueError):
                    helper("repos/native-rs/sdk/releases/assets/123",archive=True)
        with patch.object(subprocess,"run") as process:
            process.return_value.stdout=raw
            release="repos/native-rs/sdk/releases/assets/123"
            self.assertEqual(scope["gh"](release,binary=True),raw)
            self.assertEqual(process.call_args.args[0],["gh","api","-H","Accept: application/octet-stream",release])
            with self.assertRaises(ValueError):
                scope["gh"](route,archive=True,binary=True)
    def test_exact(self):
        scope["identity"](self.env)
        doc,p=scope["evidence"](self.zipped(),self.case,self.commit,17)
        scope["extract_payload"](self.pkg,self.case,p,doc["tag"])
    def test_exact_ref_identity(self):
        # A same-named branch, moved tag, annotated tag object, prefix/ref
        # array, or a commits/{name}-style response is never accepted.
        ref="tags/v1.0.0"
        expected={"ref":"refs/"+ref,"object":{"type":"commit","sha":self.commit}}
        self.assertTrue(scope["ref_matches"](expected,ref,self.commit))
        for bad in ({"ref":"refs/heads/v1.0.0","object":{"type":"commit","sha":self.commit}},
                    {"ref":"refs/"+ref,"object":{"type":"commit","sha":"d"*40}},
                    {"ref":"refs/"+ref,"object":{"type":"tag","sha":self.commit}},
                    [expected],{"sha":self.commit}):
            self.assertFalse(scope["ref_matches"](bad,ref,self.commit))
        self.assertFalse(scope["ref_matches"](expected,"heads/main",self.commit))
        # All three release rechecks must use explicit Git refs.
        self.assertNotIn("/commits/",yaml)
        self.assertEqual(yaml.count("def ref_matches("),3)
        self.assertEqual(yaml.count("/git/ref/heads/main"),3)
        self.assertEqual(yaml.count("/git/ref/heads/{branch}"),1)
        self.assertEqual(yaml.count("/git/ref/tags/"),4)
    def test_context_switch(self):
        for k,v in (("GITHUB_REPOSITORY_ID","42"),("GITHUB_REPOSITORY_OWNER_ID","42"),
                    ("GITHUB_EVENT_NAME","pull_request"),("GITHUB_REF","refs/tags/v1"),
                    ("GITHUB_WORKFLOW_REF",self.repo+"/.github/workflows/other.yml@refs/heads/main"),
                    ("RUNNER_ENVIRONMENT","self-hosted"),("GITHUB_SHA","main"),("GITHUB_RUN_ATTEMPT","0")):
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

# This unit tests the structural claim checks *after* gh has verified a real
# signature in the workflow. Here, all JSON is synthetic and never an
# authorization, token, certificate, or claim of successful crypto verification.
class VerifiedClaimPolicy(unittest.TestCase):
    def setUp(self):
        import copy
        import os
        import tempfile
        self.os=os
        self.oldcwd=Path.cwd()
        self.tmp=tempfile.TemporaryDirectory()
        self.root=Path(self.tmp.name)
        os.chdir(self.root)
        self.sha="a"*64; self.signer="b"*40; self.commit="c"*40
        self.repo="native-rs/clip"; self.repo_id="1491166842"
        self.ref=self.repo+"/.github/workflows/windows.yml@refs/heads/main"
        source="https://github.com/"+self.repo
        uri="https://github.com/native-rs/sdk/.github/workflows/release-binding-attest.yml@"+self.signer
        self.cert={"buildSignerDigest":self.signer,"buildSignerURI":uri,"subjectAlternativeName":uri,
                   "issuer":"https://token.actions.githubusercontent.com","runnerEnvironment":"github-hosted",
                   "sourceRepositoryURI":source,"sourceRepositoryDigest":self.commit,
                   "sourceRepositoryIdentifier":self.repo_id,"sourceRepositoryOwnerURI":"https://github.com/native-rs",
                   "sourceRepositoryOwnerIdentifier":"367345899","sourceRepositoryRef":"refs/heads/main",
                   "buildConfigURI":"https://github.com/"+self.ref,"buildConfigDigest":self.commit,
                   "buildTrigger":"push","sourceRepositoryVisibilityAtSigning":"public",
                   "runInvocationURI":source+"/actions/runs/42/attempts/3"}
        self.check={"signature":{"certificate":self.cert},
                    "verifiedTimestamps":[{"type":"Tlog","uri":"https://rekor.sigstore.dev"}],
                    "statement":{"_type":"https://in-toto.io/Statement/v1","predicateType":"https://slsa.dev/provenance/v1",
                                 "subject":[{"name":"native.binding-release.v1.json","digest":{"sha256":self.sha}}]}}
        self.sig={"mediaType":"application/vnd.dev.sigstore.bundle.v0.3+json","dsseEnvelope":{},
                  "verificationMaterial":{"certificate":{},"tlogEntries":[{"inclusionProof":True,"inclusionPromise":True}]}}
        self.env={"RUNNER_TEMP":str(self.root),"GITHUB_OUTPUT":str(self.root/"outputs"),
                  "GITHUB_REPOSITORY":self.repo,"GITHUB_REPOSITORY_ID":self.repo_id,
                  "GITHUB_SHA":self.commit,"GITHUB_WORKFLOW_REF":self.ref,
                  "GITHUB_RUN_ID":"42","GITHUB_RUN_ATTEMPT":"3","SHA":self.sha}
        # Extract the exact post-gh code, not a copied implementation.
        att=yaml.split("  attest:\n",1)[1]
        block=att.split("          python3 - <<'PY'\n",1)[1].split("\n          PY\n",1)[0]
        self.code=compile("\n".join(line[10:] for line in block.split("\n")),"<verified claim policy>","exec")
    def tearDown(self):
        self.os.chdir(self.oldcwd)
        self.tmp.cleanup()
    def run_policy(self):
        from unittest.mock import patch
        Path("native.binding-release.v1.sigstore.json").write_text(json.dumps(self.sig))
        Path("native-binding-verified.json").write_text(json.dumps([{"verificationResult":self.check}]))
        with patch.dict(self.os.environ,self.env,clear=True):
            exec(self.code,{})
    def test_exact_verified_claim_shape(self):
        self.run_policy()
        self.assertIn("signer_sha="+self.signer,Path("outputs").read_text())
    def test_wrong_cert_claims_refused(self):
        for key,bad in (
            ("buildSignerDigest","d"*40),("buildSignerURI","https://github.com/native-rs/sdk/.github/workflows/keyless-canary-reusable.yml@"+self.signer),
            ("subjectAlternativeName","unrelated"),("issuer","https://other.invalid"),("runnerEnvironment","self-hosted"),
            ("sourceRepositoryIdentifier","1491169353"),("sourceRepositoryOwnerIdentifier","2"),
            ("sourceRepositoryRef","refs/pull/42/merge"),("buildConfigURI","https://github.com/native-rs/clip/.github/workflows/other.yml@refs/heads/main"),("buildConfigDigest","d"*40),
            ("runInvocationURI","https://github.com/native-rs/clip/actions/runs/42/attempts/2"),("buildTrigger","pull_request"),
            ("sourceRepositoryVisibilityAtSigning","private")):
            with self.subTest(key=key):
                old=self.cert[key];self.cert[key]=bad
                with self.assertRaises((ValueError,TypeError)):self.run_policy()
                self.cert[key]=old
    def test_unrelated_subject_and_other_log_refused(self):
        old=self.check["statement"]["subject"][0]["name"]
        self.check["statement"]["subject"][0]["name"]="native.binding-signing-canary.v1.json"
        with self.assertRaises(ValueError):self.run_policy()
        self.check["statement"]["subject"][0]["name"]=old
        self.check["verifiedTimestamps"]=[{"type":"Tlog","uri":"https://example.invalid"}]
        with self.assertRaises(ValueError):self.run_policy()

if __name__=="__main__":
    if sys.argv[1:] == ["--hosted-zip"]:
        hosted_zip()
    else:
        unittest.main()
