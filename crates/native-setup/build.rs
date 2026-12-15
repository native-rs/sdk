//! Gives the installer program its icon: the native. mark, for the file, the taskbar button and the title bar.
//!
//! The icon goes into a `.res` file written here, with no resource compiler, so `cargo install` builds it anywhere.

use std::{env, fs, path::PathBuf};

fn resource(kind: u16, id: u16, data: &[u8], out: &mut Vec<u8>) {
    let word = |v: u16| v.to_le_bytes();
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for part in [0xFFFF, kind, 0xFFFF, id] {
        out.extend(word(part));
    }
    out.extend(0u32.to_le_bytes());
    out.extend(word(0x1030));
    out.extend(word(0x0409));
    out.extend([0; 8]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

fn main() {
    println!("cargo:rerun-if-changed=assets/setup.ico");
    println!("cargo:rerun-if-changed=assets/setup.manifest");
    let windows = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if !windows || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let icon = fs::read("assets/setup.ico").expect("assets/setup.ico");
    let count = usize::from(u16::from_le_bytes([icon[4], icon[5]]));
    let mut res = vec![];
    resource(0, 0, &[], &mut res);
    let mut group = icon[..6].to_vec();
    for index in 0..count {
        let entry = &icon[6 + index * 16..22 + index * 16];
        let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        let id = index as u16 + 1;
        resource(3, id, &icon[offset..offset + size], &mut res);
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    resource(14, 1, &group, &mut res);
    resource(24, 1, include_bytes!("assets/setup.manifest"), &mut res);
    let file = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("setup.res");
    fs::write(&file, res).expect("setup.res");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    println!("cargo:rustc-link-arg-bins={}", file.display());
}
