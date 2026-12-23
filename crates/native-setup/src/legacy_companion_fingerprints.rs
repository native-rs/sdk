// Installed-file fingerprints from native-rs/sdk Actions run 50262742318.
// Setup EXE hashes, Installed Apps identity and executable hashes also agree
// with native-rs/path runs 50257239034 and 50257600110 from the official v0.3.5 assets.
const GPUI_NOTICE: Fingerprint = ("gpui-apache.txt", 10768, "752daf2fb234ca4a1fa372c073fe127f44b7b90fd2529ae44273a64f9d53da7a");
const RUSTYFILES_NOTICE: Fingerprint = ("rustyfiles.txt", 1082, "38d886dd688e01bb99f248997323abeac0643f801de267d841d019d1b9741179");
const THIRD_PARTY: Fingerprint = ("THIRD_PARTY_NOTICES.md", 614, "fd72520f2d5f7267530ba10d559fce64120dc228a0b667e9bb96f3061a2d120d");

const KNOWN: [Known; 8] = [
    Known {
        id: "native.peek",
        dir: "native/apps/peek",
        exe: "peek.exe",
        arp: "native.Peek.Preview_is1",
        display: "Peek Preview",
        from: "0.1.0",
        to: &["0.1.1", "0.1.2", "0.1.3"],
        register: &[],
        unregister: &[],
        files: &[
            ("native.json", 359, "bf01f3d95b76259cb3b5cc1cc507fd6882361bf362ce28da4831d49ebbd8995e"),
            ("Uninstall.exe", 167908, "6067e3d621f1b3f33cf9b29fbee0836f27a3b3b3b1f640edefa5ce69d8cda9ae"),
            GPUI_NOTICE,
            RUSTYFILES_NOTICE,
            THIRD_PARTY,
            ("peek.exe", 30042624, "9e97a91343bb769f5fa8c97e613fa2dc7cbfc31fcd7239b9672a55bf7f8f2fd3"),
        ],
    },
    Known {
        id: "native.find",
        dir: "native/apps/find",
        exe: "find.exe",
        arp: "native.Find.Preview_is1",
        display: "Find Preview",
        from: "0.1.0",
        to: &["0.1.1", "0.1.2", "0.1.3"],
        register: &[],
        unregister: &[],
        files: &[
            ("native.json", 334, "2e6dbb8795afa72922390b83ab77a7543abf3d92af844f5546abec16bee0d38b"),
            ("Uninstall.exe", 155620, "d323818783313966245dc49b1b158a1ea945acd3cffbf0fde186c1a693c9c395"),
            GPUI_NOTICE,
            RUSTYFILES_NOTICE,
            THIRD_PARTY,
            ("find.exe", 30029824, "b645376ba87098eb1bd7b979e59f77e496516b4caf2c591cfa4440ec16f9bcbe"),
        ],
    },
    Known {
        id: "native.disk",
        dir: "native/apps/disk",
        exe: "disk.exe",
        arp: "native.Disk.Preview_is1",
        display: "Disk Preview",
        from: "0.1.0",
        to: &["0.1.1", "0.1.2", "0.1.3"],
        register: &[],
        unregister: &[],
        files: &[
            ("native.json", 348, "b32adc8d63c0216485fe04b2fc03fe7fab651fbcdbc8aad7190750d2bb4b6606"),
            ("Uninstall.exe", 168420, "fadc6a2ebcfe644f4f5422b9a0daa22b204fad36486e465379ac3c01e98f3b56"),
            GPUI_NOTICE,
            RUSTYFILES_NOTICE,
            THIRD_PARTY,
            ("disk.exe", 30042624, "1cfa835196819e05836337e916258e413e1d683de08532cfa87048e5f17cc287"),
        ],
    },
    // https://github.com/native-rs/run/actions/runs/50455859181 : two independent
    // installations of the published 0.2.0 NSIS file, not its unrelated Inno source.
    Known {
        id: "native.run",
        dir: "native/Run Preview",
        exe: "Run.exe",
        arp: "native.Run.Preview_is1",
        display: "Run Preview",
        from: "0.2.0",
        to: &["0.2.2", "0.2.3", "0.2.4"],
        register: &["--native-register"],
        unregister: &["--native-unregister"],
        files: &[
            GPUI_NOTICE,
            ("Run.exe", 29716992, "ccb48d095900b9cd9972538cdf8fa58101120f886e53e30d70556bbf5b7e058d"),
            ("Uninstall.exe", 137488, "e74b27885305d6e4c1372e855ed50b787b91e32409e31bb05a5337ef00d11802"),
        ],
    },
    // Official NSIS 0.6.0, measured on Windows in native-rs/hub run 50456322330.
    // The historical packages/ directory is NOT acquired or traversed.
    Known {
        id: "native.hub",
        dir: "native/Hub Preview",
        exe: "Hub.exe",
        arp: "native.Hub.Preview_is1",
        display: "Hub Preview",
        from: "0.6.0",
        to: &["0.6.9", "0.6.10", "0.6.11", "0.6.12", "0.6.13", "0.6.14", "0.6.15"],
        register: &["--native-register"],
        unregister: &["--native-remove-startup"],
        files: &[
            ("gpui-apache.txt", 10768, "752daf2fb234ca4a1fa372c073fe127f44b7b90fd2529ae44273a64f9d53da7a"),
            ("Hub.exe", 34160640, "cc4aa98a63a864efde6f74221ddfd4b7c1ad3cf5ca1ca89157ffb58d8acfcd87"),
            ("Uninstall.exe", 126524, "e64e65efcfc19dc619c5357e00108fc6f3e619771df49090467e86cdbfe17ce1"),
        ],
    },
    // Official NSIS 0.6.1, measured on Windows in native-rs/hub run 50456322330.
    // The historical packages/ directory is NOT acquired or traversed.
    Known {
        id: "native.hub",
        dir: "native/Hub Preview",
        exe: "Hub.exe",
        arp: "native.Hub.Preview_is1",
        display: "Hub Preview",
        from: "0.6.1",
        to: &["0.6.9", "0.6.10", "0.6.11", "0.6.12", "0.6.13", "0.6.14", "0.6.15"],
        register: &["--native-register"],
        unregister: &["--native-remove-startup"],
        files: &[
            ("gpui-apache.txt", 10990, "79effc462cb6155d6582ad3da0a961ce15a6860a341fed8431e328f8deb90004"),
            ("Hub.exe", 17352704, "5f516f2d55b977f90bfde1af851bd8de5866d93638abc559d6e95211852f13fd"),
            ("Uninstall.exe", 63070, "a75711f0389f718436685756263a428a9330820930504090ca75d3c1ef36f713"),
        ],
    },
    // Official NSIS 0.6.2, measured on Windows in native-rs/hub run 50456819897.
    // The historical packages/ directory is NOT acquired or traversed.
    Known {
        id: "native.hub",
        dir: "native/Hub Preview",
        exe: "Hub.exe",
        arp: "native.Hub.Preview_is1",
        display: "Hub Preview",
        from: "0.6.2",
        to: &["0.6.9", "0.6.10", "0.6.11", "0.6.12", "0.6.13", "0.6.14", "0.6.15"],
        register: &["--native-register"],
        unregister: &["--native-remove-startup"],
        files: &[
            ("gpui-apache.txt", 10990, "79effc462cb6155d6582ad3da0a961ce15a6860a341fed8431e328f8deb90004"),
            ("Hub.exe", 17355264, "a57e2c0d56a9c3b7567ace07e060a0c4340cdfb603659ea912d14ac56876112e"),
            ("Uninstall.exe", 63070, "f360e79d0d9e30f88cc0bf11040c8b22610a28e2ecba57c91ccedd6df03635c4"),
        ],
    },
    // Official NSIS 0.6.3, measured on Windows in native-rs/hub run 50456819897.
    // The historical packages/ directory is NOT acquired or traversed.
    Known {
        id: "native.hub",
        dir: "native/Hub Preview",
        exe: "Hub.exe",
        arp: "native.Hub.Preview_is1",
        display: "Hub Preview",
        from: "0.6.3",
        to: &["0.6.9", "0.6.10", "0.6.11", "0.6.12", "0.6.13", "0.6.14", "0.6.15"],
        register: &["--native-register"],
        unregister: &["--native-remove-startup"],
        files: &[
            ("gpui-apache.txt", 10990, "79effc462cb6155d6582ad3da0a961ce15a6860a341fed8431e328f8deb90004"),
            ("Hub.exe", 17331712, "383168e5bc20e70d5a2b7679e28d17286269b1bccae25571244b820c8720f7ee"),
            ("Uninstall.exe", 62952, "99f89b4d7ec585d22bac01259a5a78ae70b27893dd8b4bf9f7b9a21b2cb84beb"),
        ],
    },
];

#[cfg(test)]
#[test]
fn companion_013_accepts_only_the_three_pinned_original_packages() {
    let ids = ["native.peek", "native.find", "native.disk"];
    let rows: Vec<_> = KNOWN.iter().filter(|row| ids.contains(&row.id)).collect();
    assert_eq!(rows.len(), 3);
    for id in ids {
        let row = rows.iter().find(|row| row.id == id).unwrap();
        assert_eq!(row.from, "0.1.0");
        assert_eq!(row.to, ["0.1.1", "0.1.2", "0.1.3"]);
        assert!(row.files.iter().any(|file| file.0 == row.exe));
        assert!(row.files.iter().any(|file| file.0 == "Uninstall.exe"));
        assert!(row.files.iter().any(|file| file.0 == "native.json"));
    }
}

#[cfg(test)]
#[test]
fn run_024_migration_accepts_only_the_verified_020_nsis_package() {
    let rows: Vec<_> = KNOWN.iter().filter(|row| row.id == "native.run").collect();
    assert_eq!(rows.len(), 1);
    let row = rows[0];
    assert_eq!(row.from, "0.2.0");
    assert_eq!(row.to, ["0.2.2", "0.2.3", "0.2.4"]);
    assert_eq!(row.dir, "native/Run Preview");
    assert_eq!(row.arp, "native.Run.Preview_is1");
    assert_eq!(row.exe, "Run.exe");
    assert_eq!(row.files.len(), 3);
    assert!(row.files.contains(&GPUI_NOTICE));
    assert!(row.files.contains(&("Run.exe", 29716992, "ccb48d095900b9cd9972538cdf8fa58101120f886e53e30d70556bbf5b7e058d")));
    assert!(row.files.contains(&("Uninstall.exe", 137488, "e74b27885305d6e4c1372e855ed50b787b91e32409e31bb05a5337ef00d11802")));
}
