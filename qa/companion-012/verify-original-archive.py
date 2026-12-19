"""Validate exact sealed .1.2 package, without rebuilding or invoking a program."""
import hashlib
import io
import json
import sys
import zipfile
from pathlib import Path

def sha(b):
    return hashlib.sha256(b).hexdigest()

def validate(path, output):
    pinned_archive_size = 21080473
    pinned_archive_sha = "b315a2d5fa5aeed9b798d8f92b8f4bca3d01213ec883be6084bc38b2f46abfd0"
    assets = json.loads('{"Peek-Preview-Setup-0.1.2-x64.exe":[7900739,"b54fca5b5ba1bf9a2646c91d7d4a56906e37a1d6669280a485377708c2d1b316"],"Peek-Preview-Setup-0.1.2-x64.exe.sha256":[100,"124d18a59d14ef579d8a80efccda46282af240a1b65abcb3548bf3f03d431ea3"],"Find-Preview-Setup-0.1.2-x64.exe":[7884600,"13cdadf59c6dd019990254e9e7f9817e26c753a062292851bd18b2af72ca5b4b"],"Find-Preview-Setup-0.1.2-x64.exe.sha256":[100,"1a9cf9855fe19b45afe0a800d3a7e7c8554189288e4968d08201270738c88524"],"Disk-Preview-Setup-0.1.2-x64.exe":[7897699,"efcf8123a64029f65d3c8cc9f34d51d4f299f5a659422dedb729361b9bdd03ea"],"Disk-Preview-Setup-0.1.2-x64.exe.sha256":[100,"8c69a829567e5f69a3405f731f0d2ee4efdc3cef0203ae21590f6b586a02ef01"]}')
    raw = path.read_bytes()
    if (len(raw), sha(raw)) != (pinned_archive_size, pinned_archive_sha):
        raise SystemExit("not the exact already built archive")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        names = {f"release-assets/{name}" for name in assets} | {"evidence/build.json", "evidence/clean.json"}
        entries = [item.filename for item in z.infolist() if not item.is_dir()]
        if set(entries) != names or len(entries) != len(names):
            raise SystemExit("wrong archive members")
        build = json.loads(z.read("evidence/build.json"))
        clean = json.loads(z.read("evidence/clean.json"))
        if build.get("path_source") != "44b7f81e43a5779762a3c9739a99418d59c27902" or build.get("setup_sdk") != "1bcb63f9567b8fad8df450b10f1fedee9be642fc" or build.get("runtime_sdk") != "464e45acd02f2d439414db23b2709c9f49af5260" or build.get("design") != "2ad196d9a4d106831f4df29f02643071a7b9f803" or clean[-1].get("result") != "PASS":
            raise SystemExit("build or clean provenance differs")
        for name,(size,digest) in assets.items():
            value=z.read(f"release-assets/{name}")
            if (len(value), sha(value)) != (size,digest):
                raise SystemExit("wrong staged bytes")
            if name.endswith(".exe"):
                if not value.startswith(b"MZ") or z.read(f"release-assets/{name}.sha256").decode("ascii").splitlines() != [f"{digest}  {name}"]:
                    raise SystemExit("bad staged EXE or sidecar")
        output.mkdir(exist_ok=False)
        for file in sorted(names):
            dest = output / file
            dest.parent.mkdir(exist_ok=True)
            with dest.open("xb") as f:
                f.write(z.read(file))
    print("Verified original CI archive and exact six assets, reused without rebuilding.")

if __name__ == "__main__":
    validate(Path(sys.argv[1]), Path(sys.argv[2]))
