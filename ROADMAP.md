# QueryForgeDB roadmap

v0.1 storage, v0.2 snapshots, v0.3 SQL parsing, v0.4 table CRUD and v0.5 integer indexing are implemented. All later milestones are planned. Each row describes what must work before tagging that version.

| Version | Implementation | Acceptance test |
| --- | --- | --- |
| 0.1 | In-memory binary key-value store and shell | Replace, delete and scan out-of-order keys. Check missing and empty values separately. |
| 0.2 | Versioned disk snapshots and fallible file API | Save, close and reopen a store. Reject truncated records and unknown versions without changing live data. |
| 0.3 | SQL tokenizer, recursive descent parser and syntax tree | Parse quoted strings, precedence and CRUD statements. Report the offset of invalid tokens and reject trailing input. |
| 0.4 | Schema catalog, typed rows, CREATE TABLE and CRUD | Reopen a table after insert, update and delete. Reject duplicate primary keys and incorrect types. |
| 0.5 | Page-backed B+ tree with linked leaves | Force root splits, merges and range scans with small pages. Compare randomized mutations with the in-memory store. |
| 0.6 | Logical and physical plans, filters, projection and EXPLAIN | Show an index lookup for primary key equality. Verify a full scan produces identical results. |
| 0.7 | Inner joins, GROUP BY, COUNT and SUM | Check duplicate matches, empty inputs, NULL handling and multiple groups against hand-calculated fixtures. |
| 0.8 | BEGIN, COMMIT, ROLLBACK and serialized transactions | Run competing sessions using Tokio. Verify rollback and prevent dirty reads. Document the isolation model. |
| 0.9 | Write-ahead log, commit sync, checkpoint and replay | Kill the process at write boundaries. Recover acknowledged commits, exclude incomplete transactions and replay twice safely. |
| 1.0 | Criterion benchmarks, compatibility guide and release | Publish seeded point lookup, scan, join and commit results with hardware, data sizes, build flags and reproduction commands. |

## v0.2 snapshot design

1. Add a snapshot module under `src/storage/`. Encode a magic header, version and record count followed by length-prefixed key and value bytes. Specify byte order and allocation limits.
2. Stream the ordered scan into a temporary file in the destination directory. Sync before replacement and document platform-specific failure behavior.
3. Decode into a fresh store. Reject duplicate keys, excessive lengths, partial reads and unexpected trailing bytes. Swap only after validation.
4. Add round-trip and corruption tests using isolated temporary directories. Snapshot persistence alone does not guarantee transaction durability.

## Next pull request · query plans

Expose the scan and integer index choices through EXPLAIN, separate logical operations from physical access methods and test that plans preserve results. The v0.5 index uses fixed-capacity memory pages. Persistent index pages and incremental maintenance across SQL writes remain future work.

## Planned query path

The SQL parser produces a syntax tree. The binder resolves table and column names against the catalog. The planner chooses scans or index lookups. The executor streams rows through filters, joins and aggregates. Transactions coordinate access to pages and the recovery log.

Keep the core synchronous. Introduce Tokio at the session boundary and Criterion in the benchmark harness so neither becomes a required dependency of the storage layer.
