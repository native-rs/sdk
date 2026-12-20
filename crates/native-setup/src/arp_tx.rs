//! Bounded journal for the values Setup owns in an *existing* Installed Apps key.
use serde::Serialize;
use std::io;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct Raw {
    pub(crate) kind: u32,
    pub(crate) bytes: Vec<u8>,
}
impl Raw {
    pub(crate) fn text(s: &str) -> Self {
        Self {
            kind: 1,
            bytes: s
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect(),
        }
    }
    pub(crate) fn number(n: u32) -> Self {
        Self {
            kind: 4,
            bytes: n.to_le_bytes().to_vec(),
        }
    }
}
pub(crate) trait Values {
    fn get(&mut self, name: &str) -> io::Result<Option<Raw>>;
    fn put(&mut self, name: &str, value: &Raw) -> io::Result<()>;
    fn delete_value(&mut self, name: &str) -> io::Result<()>;
}
pub(crate) struct Failure {
    pub(crate) error: io::Error,
    pub(crate) recovery_incomplete: bool,
}
impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self {
            error,
            recovery_incomplete: false,
        }
    }
}
/// Read the full old bytes/type (including non-standard existing types and absence),
/// journal before touching anything, and reverse only writes made by this attempt.
pub(crate) fn publish(
    store: &mut impl Values,
    changes: &[(&'static str, Raw)],
    journal: impl FnOnce(&[(&'static str, Option<Raw>)]) -> io::Result<()>,
) -> Result<(), Failure> {
    let before = changes
        .iter()
        .map(|(k, _)| Ok((*k, store.get(k)?)))
        .collect::<io::Result<Vec<_>>>()?;
    journal(&before)?;
    let mut touched = Vec::new();
    let result = (|| -> io::Result<()> {
        for (i, (k, new)) in changes.iter().enumerate() {
            if store.get(k)? != before[i].1 {
                return Err(io::Error::other(format!("registry value changed: {k}")));
            }
            if before[i].1.as_ref() == Some(new) {
                continue;
            }
            // A writer may have applied a change before reporting failure.
            touched.push(i);
            store.put(k, new)?;
        }
        Ok(())
    })();
    let Err(error) = result else {
        return Ok(());
    };
    let mut failed = false;
    for i in touched.into_iter().rev() {
        let (k, new) = &changes[i];
        let old = &before[i].1;
        let restored = (|| {
            let present = store.get(k)?;
            if &present == old {
                return Ok(());
            }
            if present.as_ref() != Some(new) {
                return Err(io::Error::other("registry ownership changed"));
            }
            match old {
                Some(v) => store.put(k, v),
                None => store.delete_value(k),
            }
        })();
        failed |= restored.is_err();
    }
    Err(Failure {
        error,
        recovery_incomplete: failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Fixture {
        rows: BTreeMap<String, Raw>,
        stop: Option<(usize, bool)>,
        writes: usize,
        fail_recovery: bool,
    }
    impl Values for Fixture {
        fn get(&mut self, k: &str) -> io::Result<Option<Raw>> {
            Ok(self.rows.get(k).cloned())
        }
        fn put(&mut self, k: &str, v: &Raw) -> io::Result<()> {
            self.writes += 1;
            let fail = self.stop.filter(|(i, _)| *i == self.writes);
            if fail.is_none_or(|(_, after)| after) {
                self.rows.insert(k.to_owned(), v.clone());
            }
            if fail.is_some() || self.fail_recovery && self.writes > 2 {
                return Err(io::Error::other("fault"));
            }
            Ok(())
        }
        fn delete_value(&mut self, k: &str) -> io::Result<()> {
            self.rows.remove(k);
            Ok(())
        }
    }
    fn fixture() -> (Fixture, Vec<(&'static str, Raw)>) {
        let rows = BTreeMap::from([
            ("version".to_owned(), Raw::text("0.1.0")),
            (
                "size".into(),
                Raw {
                    kind: 3,
                    bytes: vec![0, 255, 1],
                },
            ),
            ("foreign".into(), Raw::text("keep")),
        ]);
        (
            Fixture {
                rows,
                stop: None,
                writes: 0,
                fail_recovery: false,
            },
            vec![
                ("version", Raw::text("0.1.1")),
                ("new", Raw::text("value")),
                ("size", Raw::number(42)),
            ],
        )
    }
    #[test]
    fn restores_types_absence_and_unrelated_values_at_every_failure() {
        for step in 1..=3 {
            for after in [false, true] {
                let (mut f, v) = fixture();
                let start = f.rows.clone();
                f.stop = Some((step, after));
                let bad = publish(&mut f, &v, |old| {
                    assert_eq!(old.len(), 3);
                    Ok(())
                })
                .err()
                .unwrap();
                assert!(!bad.recovery_incomplete);
                assert_eq!(f.rows, start);
            }
        }
    }
    #[test]
    fn unjournaled_update_never_writes() {
        let (mut f, v) = fixture();
        let original = f.rows.clone();
        let e = publish(&mut f, &v, |_| Err(io::Error::other("disk full")))
            .err()
            .unwrap();
        assert!(!e.recovery_incomplete);
        assert_eq!(e.error.to_string(), "disk full");
        assert_eq!(original, f.rows);
        assert_eq!(f.writes, 0);
    }
    #[test]
    fn failed_undo_reports_incomplete() {
        let (mut f, v) = fixture();
        f.stop = Some((2, true));
        f.fail_recovery = true;
        let e = publish(&mut f, &v, |_| Ok(())).err().unwrap();
        assert!(e.recovery_incomplete);
    }
}
