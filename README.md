# QueryForgeDB

A small relational database engine built in Rust, one subsystem at a time.

**v0.5 development** · [Roadmap](ROADMAP.md) · [MIT license](LICENSE)

The shell supports ordered key-value storage and explicit disk snapshots.
Use `save demo.qfdb` before quitting and `load demo.qfdb` in a new session.
Loading replaces all live entries, including unsaved changes. A failed load leaves them intact.
The `parse` command displays a SQL syntax tree. It never executes statements.

## Run SQL

Start `cargo run --quiet` and enter one command per line.

```text
sql CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT, age INT);
sql INSERT INTO users VALUES (7, 'O''Brien', 21);
sql UPDATE users SET age = age + 1 WHERE id = 7;
sql SELECT name, age FROM users WHERE age >= 18;
save users.qfdb
sql DELETE FROM users WHERE id = 7;
load users.qfdb
sql SELECT * FROM users;
```

Loading the snapshot restores the deleted row with age 22. Save explicitly before quitting.
The [executor](src/engine.rs) accepts INTEGER (INT) and TEXT columns with one optional
single-column primary key. Omitted fields become NULL. Primary keys must be unique and non-null.
UPDATE evaluates each assignment against the original row. A failed statement leaves the stored table unchanged.

Writes decode and validate one entire table at a time. Each schema and its rows
share one JSON value under a reserved binary key (hex FF followed by `sql/` and the table name).
The 16 MiB snapshot field limit applies to each encoded table. The 64 MiB aggregate limit still
applies when saving. Transactions and automatic saves are planned.

## Integer primary key index

The first SELECT on a table decodes its rows and builds an in-memory [B+ tree](src/index.rs)
for an integer primary key. The store caches one decoded table. Repeat a query on the same
table to reuse the index. A write, deletion or successful snapshot load clears the cache.
Snapshots store the rows and schema. The tree is rebuilt on demand.

```text
sql SELECT name FROM users WHERE id = 7;
sql SELECT id FROM users WHERE id >= 3;
```

The indexed path accepts a primary key on the left and an integer literal on the right
with `=`, `<`, `<=`, `>` or `>=`. Range queries follow linked leaf pages and sort row positions
to preserve scan order. Broad ranges can cost more than a scan. Compound predicates,
text keys and expressions such as `id + 0 = 7` use a full scan. No speedup is claimed
for the initial decode or for writes.

## Inspect SQL

Run `cargo run --quiet` and enter one line at a time.

```text
parse SELECT id, name FROM users WHERE age >= 18 AND active = 1;
parse INSERT INTO users (id, name) VALUES (7, 'O''Brien');
parse UPDATE users SET age = age + 1 WHERE id = 7;
parse DELETE FROM users WHERE id = 7;
```

Use [sql::parse](src/sql.rs) for an owned statement or [sql::tokenize](src/sql/lexer.rs) for borrowed tokens.
Error offsets count UTF-8 bytes from zero after the command prefix.
ASCII identifiers fold to lowercase. Strings preserve Unicode and use doubled single quotes.
Expressions support integer literals up to i64::MAX, NULL, parentheses, unary minus,
multiplication and division, addition and subtraction, comparisons, AND and OR in descending precedence.
Each statement permits 128 expression calls including operands and grouped expressions.
SELECT accepts column names or a wildcard. INSERT accepts one row.
Comments, joins, aliases, quoted identifiers, schema changes other than CREATE TABLE and multiple statements are outside this subset.

## Try it

With stable Rust and Cargo installed, run these commands.

```sh
git clone https://github.com/ohi07/QueryForgeDB.git
cd QueryForgeDB
cargo run --quiet
```

Enter one command per line. Keys and values in the shell are single words.

```text
put user:2 Ada
put user:1 Ohi
scan
get user:2
del user:2
get user:2
quit
```

The scan prints `user:1 = Ohi` before `user:2 = Ada` because keys are sorted by bytes.
The last lookup prints `(missing)`.

## How it works

- [Shell](src/main.rs) reads commands from standard input and formats results.
- [Library](src/lib.rs) exposes [MemoryStore](src/storage.rs). It owns binary keys and values, but reads and scans borrow slices to avoid copying.
- [Storage tests](tests/storage.rs) cover replacement, deletion, missing keys and byte ordering.

The ordered byte store uses BTreeMap. [Index tests](tests/index.rs) compare the custom B+ tree with a separate BTreeMap under mixed mutations.

## Contributing

Pick a task from the [roadmap](ROADMAP.md). Keep a pull request focused on one behavior and add a regression test. For disk format changes, include an example byte layout and a malformed input case.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Snapshot format v1

[Snapshot implementation](src/storage/snapshot.rs) · [Failure tests](tests/snapshot.rs)

The header contains four ASCII bytes `QFDB`, version byte 01 and a little-endian u32 record count.
Each record stores the key length, key bytes, value length and value bytes. Both lengths are little-endian u32.
For example, one key x with value y encodes as follows.

```text
51 46 44 42 01  01 00 00 00  01 00 00 00 78  01 00 00 00 79
```

The reader and writer limit snapshots to 100,000 entries, 16 MiB per field and 64 MiB of combined key and value bytes.
The shell accepts single-word paths. Use the Rust API for paths containing spaces.

Save syncs a temporary file in the destination directory before replacing the target.
On Windows an open destination may prevent replacement. On Unix the parent directory is not synced,
so a power failure can lose the rename. Use one writer per file. There is no locking, checksum,
automatic saving or transaction log. Structurally valid byte changes can go undetected.
