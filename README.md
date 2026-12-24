# QueryForgeDB

A small relational database engine built in Rust, one subsystem at a time.

**v0.1 development** · [Roadmap](ROADMAP.md) · [MIT license](LICENSE)

The first milestone is an in-memory key-value store with an interactive shell.
Data lasts for one process. Disk storage and SQL are planned.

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

The standard library's BTreeMap provides the initial ordered store. Its scan results will serve as a reference when testing the custom B+ tree in v0.5.

## Contributing

Pick a task from the [roadmap](ROADMAP.md). Keep a pull request focused on one behavior and add a regression test. For disk format changes, include an example byte layout and a malformed input case.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
