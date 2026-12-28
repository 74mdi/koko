# How a migration gets proved

A migration that corrupts is not a defect you get a second run at. Prove it on the thing that will actually be
opened, not on a specimen made for the occasion.

1. **Old binary from its tag.** `git worktree add /tmp/old vX.Y.Z` and build the server there, so the database is
   written by the code that wrote the databases in the field - not by the code under test.
2. **A real database.** Run that binary on a fresh file and use it the way a person would: register, create a
   server and channels, post messages, delete a channel. Then stop it and copy the file *with its `-wal` and
   `-shm`*, or the copy will be an empty database and the test will pass for the wrong reason.
3. **Reproduce the fault on it.** Whatever the migration is meant to fix, do it first with the old binary and watch
   it fail. For the channel-id fix that was: delete channel 4, create a channel, get id 4 again.
4. **Migrate the copy with the new binary**, then require, by querying rather than by reading the schema:

   - `PRAGMA integrity_check` is `ok`
   - `PRAGMA foreign_key_check` returns no rows - foreign keys are off during a rebuild, so a dangling reference
     would survive it silently and only show up later as a query returning nothing
   - every row count matches the copy taken before, and the columns later migrations added still hold their values
   - no `<table>_new_ids` leftover, and every index is still present
   - opening a second time changes nothing: the stored `CREATE` statements are byte-identical and
     `sqlite_sequence` has not moved - that is what idempotent means in evidence rather than in an adjective
   - the behaviour the migration exists for now holds on the migrated file (delete channel, create channel, the
     new id is higher than the deleted one)

Say which of those checks carries the proof. A fresh-database test proves the new schema; only the migrated copy
proves what happens to data that already exists.

## Rebuilds, not `writable_schema`

The channel-id fix rebuilds the table inside one `BEGIN IMMEDIATE`: create with `AUTOINCREMENT`, copy with an
explicit column list from `pragma_table_info`, drop, rename, re-run the indexes found on the table, commit - with
a rollback on failure. Nothing writes to `sqlite_master` by hand, because a malformed edit there leaves a
database that will not open at all, and the failure shows up on the user's next launch rather than in a test.
