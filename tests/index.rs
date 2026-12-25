use queryforgedb::index::BPlusTree;
use std::collections::BTreeMap;

#[test]
fn split_collapse_and_reuse() {
    let mut tree = BPlusTree::default();
    for _ in 0..3 {
        for i in (0..2000).rev() {
            assert_eq!(tree.insert(i, i as usize), None);
        }
        for i in 0..2000 {
            assert_eq!(tree.get(i), Some(i as usize));
            assert_eq!(tree.remove(i), Some(i as usize));
        }
        assert!(tree.range(i64::MIN, i64::MAX).is_empty());
    }
    tree.insert(i64::MIN, 0);
    tree.insert(i64::MAX, 1);
    assert_eq!(tree.get(i64::MAX), Some(1));
    assert!(tree.range(1, -1).is_empty());
}

#[test]
fn compare_mixed_operations_with_ordered_map() {
    let mut tree = BPlusTree::default();
    let mut model = BTreeMap::new();
    let mut seed = 42u64;
    for row in 0..30000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let key = ((seed >> 32) % 1001) as i64 - 500;
        if seed & 1 == 0 {
            assert_eq!(tree.insert(key, row), model.insert(key, row));
        } else {
            assert_eq!(tree.remove(key), model.remove(&key));
        }
        assert_eq!(tree.get(key), model.get(&key).copied());
        if row % 31 == 0 {
            let expected: Vec<_> = model.range(key..=key + 70).map(|(&k, &v)| (k, v)).collect();
            assert_eq!(tree.range(key, key + 70), expected);
        }
    }
    let all: Vec<_> = model.into_iter().collect();
    assert_eq!(tree.range(i64::MIN, i64::MAX), all);
}
