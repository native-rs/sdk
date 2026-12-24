#!/usr/bin/env python3
"""Nonauthority rehearsal only: executes exact reviewed production helper functions on an old draft.
No production workflow invokes this module. No GitHub writes, signature APIs or draft mutation.
"""
import ast, hashlib, io, json, os, pathlib, re, subprocess, sys, zipfile

REAHEARSAL_BRANCH = "ci/binding-handoff-rehearsal"
OLD = "8d729fb57f51d2cf41451f97a627f61881c516bb"
REPO = "native-rs/srez"
RID = 1491166455
SDK = "67d01a2783b73f288c7a04e0262c3ce936ded147"
BRIDGE = "80cc2c43728a94cc52830760ac437de21b75ff17"
ASSET = "Srez-Preview-Setup-0.1.29-x64.exe"
WANT = dict(asset_name=ASSET,asset_bytes=16869679,asset_sha256="ecf0b7d1adbf3f190e4707d4980c69fae7692dc92a333690a1dd86f47040d98a",
            installed_exe_bytes=2585088,installed_exe_sha256="3ea546cc017418a23c23bd37eb12fc8ad055b68131e5b7c2470ee90c18218079")
e=os.environ
def need(condition,message):
    if not condition: raise ValueError(message)
def sha(b): return hashlib.sha256(b).hexdigest()
def configure():
    need(e["GITHUB_REPOSITORY"]==REPO and e["GITHUB_REPOSITORY_ID"]==str(RID)
         and e["GITHUB_REPOSITORY_OWNER_ID"]=="367345899" and e["GITHUB_EVENT_NAME"]=="push"
         and e["GITHUB_REF"]=="refs/heads/"+REAHEARSAL_BRANCH
         and e["GITHUB_WORKFLOW_REF"]==REPO+"/.github/workflows/binding-handoff-rehearsal.yml@refs/heads/"+REAHEARSAL_BRANCH
         and e["RUNNER_ENVIRONMENT"]=="github-hosted","not fixed nonauthority rehearsal caller")
    return e["GITHUB_SHA"],int(e["GITHUB_RUN_ID"]),int(e["GITHUB_RUN_ATTEMPT"])
def scope():
    yaml=pathlib.Path("reviewed/.github/workflows/release-binding-attest.yml").read_text()
    block=yaml.split("          python3 - <<'PY'\n",1)[1].split("\n          PY\n",1)[0]
    a={"__name__":"reviewed_assemble"}
    exec(compile("\n".join(x[10:] for x in block.split("\n")),"<reviewed assemble>","exec"),a)
    block=yaml.split("  seal:\n",1)[1].split("          python3 - <<'PY'\n",1)[1].split("\n          PY\n",1)[0]
    tree=ast.parse("\n".join(x[10:] for x in block.split("\n")))
    b={"hashlib":hashlib,"io":io,"json":json,"os":os,"pathlib":pathlib,"re":re,"subprocess":subprocess,"zipfile":zipfile}
    exec(compile(ast.Module(body=[node for node in tree.body if isinstance(node,ast.FunctionDef)],type_ignores=[]),"<reviewed seal helpers>","exec"),b)
    return a,b
def output(**kw):
    with open(e["GITHUB_OUTPUT"],"a") as f:
        for k,v in kw.items():f.write(f"{k}={v}\n")
def write(p,data):
    p.parent.mkdir(parents=True,exist_ok=True)
    raw=(json.dumps(data,sort_keys=True,separators=(",",":"))+"\n").encode()
    p.write_bytes(raw)
    return sha(raw)
def assemble():
    commit,run,attempt=configure()
    a,_=scope(); g=a["gh"]; case=a["CASES"][REPO]; base="repos/"+REPO
    info=g(base); need(info["id"]==RID and info["owner"]["id"]==367345899 and not info["private"] and not info["fork"],"wrong repository")
    j=a["paginate"](f"{base}/actions/runs/{run}/attempts/{attempt}/jobs","jobs")
    at=a["paginate"](f"{base}/actions/runs/{run}/artifacts","artifacts")
    job,artifact,z=a["stage_origin"](base,case,commit,run,attempt,j,at,branch=REAHEARSAL_BRANCH)
    r,asset,b,receipt_sha=a["stage_open"](z,case,commit,run,attempt,{"tag":"v0.1.29"},WANT)
    need(r["release_id"]==495741738 and r["previous_id"]==494670903 and r["previous_tag"]=="v0.1.27","wrong old held draft")
    a["extract_payload"](b,case,WANT,"v0.1.29")
    lock=g(f"{base}/contents/srez/Cargo.lock?ref={OLD}")
    import base64
    a["verify_lock"](base64.b64decode(lock["content"]),{"sdk_rev":SDK,"bridge_rev":BRIDGE})
    need(a["latest_matches"](g(base+"/releases/latest"),r)
         and a["ref_matches"](g(f"{base}/git/ref/heads/{REAHEARSAL_BRANCH}"),"heads/"+REAHEARSAL_BRANCH,commit)
         and a["ref_matches"](g(base+"/git/ref/tags/v0.1.29"),"tags/v0.1.29",OLD),"old ref or current rehearsal source changed")
    # Observe actual read-only visibility; never require visibility for stage handoff.
    q=subprocess.run(["gh","api",f"{base}/releases/495741738"],stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=30)
    visible=q.returncode==0
    if visible:
        observed=json.loads(q.stdout)
        need(observed["id"]==r["release_id"] and observed["draft"] is True and observed["target_commitish"]==OLD,"unexpected draft read")
    else:
        need(b"404" in q.stderr or b"403" in q.stderr,"unexpected visibility response")
    p=dict(component=case[1],protocol=case[5],repo=REPO,repo_id=RID,release_id=r["release_id"],tag=r["tag"],commit=commit,
           family="native-setup",arp=case[4],publisher="native.",asset=asset["name"],asset_id=asset["id"],asset_bytes=asset["size"],
           asset_sha256=WANT["asset_sha256"],exe=case[3],exe_bytes=WANT["installed_exe_bytes"],exe_sha256=WANT["installed_exe_sha256"],
           attestation_run=run,attestation_attempt=attempt,stage_job=job["id"],stage_artifact=artifact["id"],
           stage_sha256=artifact["digest"][7:],stage_receipt_sha256=receipt_sha)
    data=dict(schema="native.binding-handoff-canary.fixture.v1",authority=False,original_draft_commit=OLD,
              read_only_draft_visible=visible,sdk_rev=SDK,bridge_rev=BRIDGE,proof=p)
    s=write(pathlib.Path(e["RUNNER_TEMP"])/"fixture/native.binding-handoff-canary.fixture.v1.json",data)
    output(manifest_sha=s,stage_artifact=artifact["id"])
    print("Actual immutable stage validated in read-only context; old draft visible:",visible)
def seal():
    commit,run,attempt=configure(); _,h=scope()
    raw=(pathlib.Path(e["RUNNER_TEMP"])/"fixture/native.binding-handoff-canary.fixture.v1.json").read_bytes()
    need(0<len(raw)<=16384 and sha(raw)==e["MANIFEST_SHA"],"fixture changed")
    doc=h["parse"](raw);p=doc["proof"]
    need(doc["schema"]=="native.binding-handoff-canary.fixture.v1" and doc["authority"] is False
         and doc["original_draft_commit"]==OLD and p["commit"]==commit and p["repo_id"]==RID
         and p["attestation_run"]==run and p["attestation_attempt"]==attempt,"foreign test fixture")
    j,z=h["verify_independent"]("repos/"+REPO,RID,run,attempt,p,doc,"binding-clean","native.srez-native-binding-clean.json",
                                int(e["PROOF_ARTIFACT"]),e["PROOF_SHA"],branch=REAHEARSAL_BRANCH)
    r=h["verify_stage_again"]("repos/"+REPO,RID,run,attempt,p,OLD,branch=REAHEARSAL_BRANCH)
    need(r["release_id"]==495741738 and r["previous_id"]==494670903,"old held draft changed")
    p.update(attestation_job=j["id"],attestation_artifact=int(e["PROOF_ARTIFACT"]),attestation_sha256=sha(z))
    doc["schema"]="native.binding-handoff-canary.v1"
    s=write(pathlib.Path(e["RUNNER_TEMP"])/"canary/native.binding-handoff-canary.v1.json",doc)
    output(manifest_sha=s)
    print("Actual independent PE and exact stage archive reverified, sealed nonauthority fixture")
if __name__=="__main__":
    {"assemble":assemble,"seal":seal}[sys.argv[1]]()
