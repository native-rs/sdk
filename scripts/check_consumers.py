"""Verify the Rust sources embedded in sibling native-rs repositories, offline."""
from argparse import ArgumentParser
from pathlib import Path
import sys

APPS = ("bridge", "clip", "flow", "hub", "pack", "path", "run", "srez")


def bindings(repo):
    vendor = Path(repo, "vendor")
    if repo in ("path", "pack"):
        base = vendor / "native-sdk/crates"
        yield Path("sdk/crates/native-ui/src"), base / "native-ui/src"
        yield Path("sdk/crates/native-ui/build.rs"), base / "native-ui/build.rs"
    else:
        base = vendor
    yield Path("sdk/crates/native-contracts/src"), base / "native-contracts/src"
    if repo in ("flow", "hub", "run"):
        yield Path("bridge/src"), vendor / "native-bridge/src"


def members(path):
    if path.name.endswith(".rs"):
        return {Path(path.name)} if path.is_file() else set()
    return {p.relative_to(path) for p in path.rglob("*.rs") if p.is_file()}


def check(root, repos):
    issues = []
    count = 0
    for repo in sorted(set(repos)):
        for origin, target in bindings(repo):
            expected, actual = members(root / origin), members(root / target)
            if not expected:
                issues.append(f"{origin}: no source files")
                continue
            if origin.suffix:
                origin, target = origin.parent, target.parent
            for name in sorted(expected | actual):
                if name not in actual:
                    issues.append(f"{target / name}: missing")
                elif name not in expected:
                    issues.append(f"{target / name}: extra file")
                else:
                    count += 1
                    # Git on Windows can convert LF on checkout.
                    if (root / origin / name).read_text(encoding="utf-8") != (
                        root / target / name
                    ).read_text(encoding="utf-8"):
                        issues.append(f"{target / name} differs from {origin / name}")
    return count, issues


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--only", nargs="+", choices=APPS)
    args = parser.parse_args()
    count, issues = check(args.root, args.only or APPS)
    if issues:
        sys.exit("\n".join(issues))
    print(f"Verified {count} Rust sources across {len(set(args.only or APPS))} consumers")
