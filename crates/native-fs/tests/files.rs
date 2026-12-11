use native_fs::{ListingError, copy_file, scan, sort_by_name};
use std::{cell::Cell, fs};

#[test]
fn scan_preserves_names_and_stops_after_the_current_batch() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("Рабочие файлы")).unwrap();
    for name in ["Отчёт 10.txt", "Отчёт 2.txt", "Другой.log"] {
        fs::write(temp.path().join(name), b"test").unwrap();
    }
    let mut entries = Vec::new();
    assert_eq!(scan(temp.path(), 2, || false, |batch| {
        assert!(batch.len() <= 2);
        entries.extend(batch);
    }).unwrap(), 4);
    sort_by_name(&mut entries);
    assert_eq!(entries[0].name, "Рабочие файлы");
    assert_eq!(entries[2].name, "Отчёт 2.txt");
    assert_eq!(entries[3].size, Some(4));
    let received = Cell::new(0);
    assert!(matches!(scan(temp.path(), 1, || received.get() == 1, |batch| {
        received.set(received.get() + batch.len());
    }), Err(ListingError::Cancelled)));
}

#[test]
fn copying_keeps_the_existing_target_and_removes_cancelled_temporary_output() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let dest = temp.path().join("destination");
    fs::write(&source, vec![1; 256 * 1024]).unwrap();
    fs::write(&dest, b"keep").unwrap();
    assert!(copy_file(&source, &dest, || false, |_| {}).is_err());
    assert_eq!(fs::read(&dest).unwrap(), b"keep");
    fs::remove_file(&dest).unwrap();
    let progressed = Cell::new(false);
    assert!(copy_file(&source, &dest, || progressed.get(), |_| progressed.set(true)).is_err());
    assert!(!dest.exists());
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    copy_file(&source, &dest, || false, |_| {}).unwrap();
    assert_eq!(fs::read(&source).unwrap(), fs::read(&dest).unwrap());
}
