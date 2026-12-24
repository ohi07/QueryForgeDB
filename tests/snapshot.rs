use queryforgedb::storage::MemoryStore;
use std::fs;

#[test]
fn reopen_and_replace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.qfdb");
    let mut original = MemoryStore::default();
    original.save(&path).unwrap();
    let mut reader = MemoryStore::default();
    reader.put(b"old", b"value");
    reader.load(&path).unwrap();
    assert_eq!(reader.scan().count(), 0);
    original.put(&[], &[255, 0]);
    original.put(&[0], &[]);
    original.save(&path).unwrap();
    drop(original);
    reader.load(&path).unwrap();
    assert_eq!(reader.get(&[]), Some(&[255, 0][..]));
    assert_eq!(reader.get(&[0]), Some(&[][..]));
}

#[test]
fn reject_invalid_files_without_mutating_live_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.qfdb");
    let mut db = MemoryStore::default();
    db.put(b"x", b"y");
    db.save(&path).unwrap();
    let valid = fs::read(&path).unwrap();
    assert_eq!(valid, b"QFDB\x01\x01\0\0\0\x01\0\0\0x\x01\0\0\0y");
    db.put(b"live", b"keep");
    let mut bad: Vec<_> = (0..valid.len()).map(|n| valid[..n].to_vec()).collect();
    for i in [0, 4, 8, 12, 17] {
        let mut bytes = valid.clone();
        bytes[i] = 255;
        bad.push(bytes);
    }
    let mut duplicate = valid.clone();
    duplicate[5] = 2;
    duplicate.extend_from_slice(&valid[9..]);
    bad.push(duplicate);
    let mut trailing = valid;
    trailing.push(1);
    bad.push(trailing);
    for bytes in bad {
        fs::write(&path, bytes).unwrap();
        assert!(db.load(&path).is_err());
        assert_eq!(db.get(b"live"), Some(&b"keep"[..]));
    }
}

#[test]
fn failed_save_preserves_previous_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("safe.qfdb");
    let mut db = MemoryStore::default();
    db.save(&path).unwrap();
    let before = fs::read(&path).unwrap();
    db.put(b"large", &vec![0; 16 * 1024 * 1024 + 1]);
    assert!(db.save(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
