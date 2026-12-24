use queryforgedb::storage::MemoryStore;

#[test]
fn replace_and_delete() {
    let mut db = MemoryStore::default();
    assert_eq!(db.get(b"k"), None);
    assert_eq!(db.put(b"k", b"old"), None);
    assert_eq!(db.put(b"k", b"new"), Some(b"old".to_vec()));
    assert_eq!(db.get(b"k"), Some(&b"new"[..]));
    assert_eq!(db.delete(b"k"), Some(b"new".to_vec()));
    assert_eq!(db.delete(b"k"), None);
    assert_eq!(db.get(b"k"), None);
}

#[test]
fn scan_orders_binary_keys_and_preserves_empty_values() {
    let mut db = MemoryStore::default();
    db.put(&[255], &[]);
    db.put(&[], &[0]);
    db.put(&[0], &[1]);
    let keys: Vec<_> = db.scan().map(|(key, _)| key.to_vec()).collect();
    assert_eq!(keys, vec![vec![], vec![0], vec![255]]);
    assert_eq!(db.get(&[255]), Some(&[][..]));
}
