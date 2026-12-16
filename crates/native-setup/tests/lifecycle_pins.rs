//! Reproduce the pinned Windows receipt fingerprints on any host. Only
//! extracts independently pinned packages into a private disposable fixture.
use native_contracts::lifecycle::{Evidence, Refusal, Registration, inspect};
use native_setup::{Package, pack_uninstaller};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

fn sha(path: &Path) -> String {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path).unwrap(), &mut hash).unwrap();
    format!("{:x}", hash.finalize())
}

#[test]
#[ignore = "requires original x64 assets in NATIVE_SHELL_SETUP and NATIVE_PACK_SETUP"]
fn reproduce_lifecycle_pins() {
    for (var, pin) in [
        (
            "NATIVE_SHELL_SETUP",
            "2a0283861c95badc1ba7d92d8f134afc6272521c3b3c73f2fd8f10ff31d81ebc",
        ),
        (
            "NATIVE_PACK_SETUP",
            "e528a38ea638c616c8686befec27c2b64707552396ebd7527ea4acd3c60ba184",
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let package = temp.path().join("setup.exe");
        fs::copy(std::env::var_os(var).expect(var), &package).unwrap();
        assert_eq!(sha(&package), pin);
        let mut setup = Package::open(&package).unwrap().unwrap();
        assert!(!setup.is_uninstaller());
        let target = temp.path().join("Тест native");
        let files = setup.extract(&target, |_| {}).unwrap();
        let mut installed = setup.manifest.clone();
        assert!(installed.keep.is_empty());
        installed.files = files;
        let uninstall = target.join("Uninstall.exe");
        pack_uninstaller(&mut setup.program().unwrap(), &installed, &uninstall).unwrap();
        assert!(Package::open(&uninstall).unwrap().unwrap().is_uninstaller());
        let location = r"D:\Тест native";
        let program = format!(r"{location}\{}", installed.exe);
        let receipt = format!(r"{location}\Uninstall.exe");
        let row = Registration {
            key: &installed.arp,
            version: &installed.version,
            location,
            icon: &program,
            publisher: "native.",
            uninstall: &format!(r#""{receipt}""#),
            quiet_uninstall: &format!(r#""{receipt}" /silent"#),
        };
        let observed = Evidence {
            id: &installed.id,
            registrations: &[row],
            complete_and_locked: true,
            marker: &program,
            program: &program,
            program_sha256: &sha(&target.join(&installed.exe)),
            receipt: &receipt,
            receipt_sha256: &sha(&uninstall),
        };
        let owned = inspect(observed).unwrap();
        println!(
            "{:?}: pinned application and generated receipt match",
            owned.build()
        );
        // The v1 footer does NOT cover the executable stub.
        let mut bytes = fs::read(&uninstall).unwrap();
        bytes[2] ^= 1;
        fs::write(&uninstall, bytes).unwrap();
        assert!(Package::open(&uninstall).unwrap().unwrap().is_uninstaller());
        assert_eq!(
            inspect(Evidence {
                receipt_sha256: &sha(&uninstall),
                ..observed
            })
            .err(),
            Some(Refusal::Fingerprint)
        );
    }
}
