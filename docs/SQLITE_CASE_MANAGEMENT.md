# SQLite Case Management

OpenRecover creates a local SQLite database on first use with foreign keys, WAL,
transactions, and indexes. The schema includes cases, devices, acquisitions,
storage images, scan sessions, candidates, recovered files, validation results,
evidence hashes, and activity logs. Recovered media is referenced by path and is
never stored as a database blob.

Implemented commands:

```text
openrecover cases create "Case name" --description "Authorized synthetic case"
openrecover cases list
openrecover cases show 1
openrecover cases snapshot 1
```

Use `--database <path>` to select another database. Case creation and its activity
event are atomic. Scans transactionally persist acquisitions, source images,
sessions, candidates, recovered-file references, validation, hashes, and activity.
Signed case-report export remains unfinished.

