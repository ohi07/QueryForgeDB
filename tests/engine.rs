use queryforgedb::engine::{execute, Output, Value::*};
use queryforgedb::storage::MemoryStore;

fn fixture() -> MemoryStore {
    let mut db = MemoryStore::default();
    let ddl = "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT, n INT)";
    assert_eq!(execute(&mut db, ddl), Ok(Output::Created));
    execute(&mut db, "INSERT INTO t VALUES (1,'O''Brien',10)").unwrap();
    execute(&mut db, "INSERT INTO t (n,id) VALUES (20,2)").unwrap();
    db
}

#[test]
fn persist_crud_and_schema() {
    let mut db = fixture();
    let update = "UPDATE t SET n=n+2*3 WHERE id=1 AND n>=10";
    assert_eq!(execute(&mut db, update), Ok(Output::Affected(1)));
    let delete = "DELETE FROM t WHERE id=2";
    assert_eq!(execute(&mut db, delete), Ok(Output::Affected(1)));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.qfdb");
    db.save(&file).unwrap();
    let mut fresh = MemoryStore::default();
    fresh.load(&file).unwrap();
    let expected = Output::Rows(
        vec!["n".into(), "name".into()],
        vec![vec![Integer(16), Text("O'Brien".into())]],
    );
    assert_eq!(execute(&mut fresh, "SELECT n,name FROM t"), Ok(expected));
    assert!(execute(&mut fresh, "INSERT INTO t (id) VALUES (1)").is_err());
}

#[test]
fn rejected_writes_are_atomic() {
    let mut db = fixture();
    let before = execute(&mut db, "SELECT * FROM t").unwrap();
    for sql in [
        "CREATE TABLE t (x INT)",
        "CREATE TABLE bad (a INT, A TEXT)",
        "CREATE TABLE bad (a INT PRIMARY KEY, b INT PRIMARY KEY)",
        "INSERT INTO t VALUES (3,1,0)",
        "INSERT INTO t (name) VALUES ('no key')",
        "INSERT INTO t VALUES (1,'duplicate',2)",
        "UPDATE t SET id=1",
        "UPDATE t SET n=10/(2-id)",
        "UPDATE t SET n=9223372036854775807+n",
        "UPDATE t SET n='wrong'",
        "DELETE FROM t WHERE unknown=2",
    ] {
        assert!(execute(&mut db, sql).is_err(), "{sql}");
        assert_eq!(execute(&mut db, "SELECT * FROM t").unwrap(), before);
    }
}

#[test]
fn null_logic_and_simultaneous_assignments() {
    let mut db = fixture();
    let sql = "UPDATE t SET id=n,n=id WHERE name='x' OR id=2";
    assert_eq!(execute(&mut db, sql), Ok(Output::Affected(1)));
    let result = execute(&mut db, "SELECT n,name FROM t WHERE id=20");
    let rows = vec![vec![Integer(2), Null]];
    let names = vec!["n".into(), "name".into()];
    assert_eq!(result, Ok(Output::Rows(names, rows)));
    assert_eq!(execute(&mut db, "DELETE FROM t"), Ok(Output::Affected(2)));
    assert!(execute(&mut db, "SELECT * FROM t WHERE missing=1").is_err());
}

#[test]
fn indexed_predicates_match_scans_in_insertion_order() {
    let mut db = MemoryStore::default();
    execute(&mut db, "CREATE TABLE t (id INT PRIMARY KEY)").unwrap();
    for i in 0..101 {
        let k = (i * 37) % 101 - 50;
        execute(&mut db, &format!("INSERT INTO t VALUES ({k})")).unwrap();
    }
    for op in ["=", "<", "<=", ">", ">="] {
        for k in [-100, -50, -17, 0, 9, 50, 100] {
            let indexed = format!("SELECT * FROM t WHERE id {op} {k}");
            let scan = format!("SELECT * FROM t WHERE id+0 {op} {k}");
            let expected = execute(&mut db, &scan).unwrap();
            assert_eq!(execute(&mut db, &indexed).unwrap(), expected, "{indexed}");
        }
    }
}

#[test]
fn cache_tracks_writes_and_snapshot_replacement() {
    let mut db = fixture();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    db.save(&path).unwrap();
    let query = "SELECT n FROM t WHERE id=1";
    let original = execute(&mut db, query).unwrap();
    execute(&mut db, "UPDATE t SET id=3 WHERE id=1").unwrap();
    let empty = Output::Rows(vec!["n".into()], vec![]);
    assert_eq!(execute(&mut db, query).unwrap(), empty);
    execute(&mut db, "INSERT INTO t VALUES (1,'new',5)").unwrap();
    assert_ne!(execute(&mut db, query).unwrap(), original);
    execute(&mut db, "DELETE FROM t WHERE id=1").unwrap();
    assert_eq!(execute(&mut db, query).unwrap(), empty);
    db.load(path).unwrap();
    assert_eq!(execute(&mut db, query).unwrap(), original);
    db.delete(b"\xffsql/t");
    assert!(execute(&mut db, query).is_err());
}
