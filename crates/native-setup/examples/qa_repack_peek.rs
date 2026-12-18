// Test-only: rebuild the same verified public QA payload with the SDK under test.
use std::{io, path::PathBuf};
fn main() -> io::Result<()> {
    let v: Vec<PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
    if v.len() != 4 || v[2].exists() || v[3].exists() {
        return Err(io::Error::other("invalid QA paths"));
    }
    let mut p =
        native_setup::Package::open(&v[0])?.ok_or_else(|| io::Error::other("not a setup"))?;
    if !matches!(
        p.manifest.id.as_str(),
        "native.peek" | "native.find" | "native.disk"
    ) || p.manifest.version != "0.1.1"
        || p.is_uninstaller()
    {
        return Err(io::Error::other("wrong recipe"));
    }
    let m = p.manifest.clone();
    std::fs::create_dir(&v[2])?;
    p.extract(&v[2], |_| {})?;
    native_setup::pack(&v[1], &v[2], &m, &v[3], 1)
}
