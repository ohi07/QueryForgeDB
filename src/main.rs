use queryforgedb::storage::MemoryStore;
use std::io::{self, BufRead};

fn main() -> io::Result<()> {
    let mut db = MemoryStore::default();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if let Some(sql) = line.trim_start().strip_prefix("parse ") {
            match queryforgedb::sql::parse(sql) {
                Ok(ast) => println!("{ast:#?}"),
                Err(e) => eprintln!("SQL byte {}: {}", e.offset, e.message),
            }
            continue;
        }
        let words: Vec<_> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => continue,
            ["put", key, value] => {
                db.put(key.as_bytes(), value.as_bytes());
                println!("OK");
            }
            ["get", key] => match db.get(key.as_bytes()) {
                Some(value) => println!("{}", String::from_utf8_lossy(value)),
                None => println!("(missing)"),
            },
            ["del", key] => println!("{}", db.delete(key.as_bytes()).is_some()),
            ["scan"] => {
                for (k, v) in db.scan() {
                    let key = String::from_utf8_lossy(k);
                    println!("{key} = {}", String::from_utf8_lossy(v));
                }
            }
            ["save", path] => match db.save(path) {
                Ok(()) => println!("OK"),
                Err(err) => eprintln!("save failed: {err}"),
            },
            ["load", path] => match db.load(path) {
                Ok(()) => println!("OK"),
                Err(err) => eprintln!("load failed: {err}"),
            },
            ["quit"] => break,
            _ => eprintln!("Commands: put, get, del, scan, save, load, parse, quit"),
        }
    }
    Ok(())
}
