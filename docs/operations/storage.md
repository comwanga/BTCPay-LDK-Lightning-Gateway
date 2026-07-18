# Gateway storage operations

## Scope

The SQLite database stores only gateway-owned operational state:

- hashed idempotency identities and normalized request digests;
- operation correlation, lifecycle, result references, and safe errors;
- reconciliation queue state and safe normalized errors;
- backend network, version, capability, and freshness observations;
- SQLx migration history.

It does not store LDK seed material, private keys, API credentials, raw
idempotency keys, invoices, channel monitors, wallet transactions, or an LDK
wallet/channel database. Backing up this database does not back up LDK Server.

## Startup

The gateway opens the configured `storage.path`, applies embedded migrations,
verifies that a write transaction can start, and runs SQLite integrity and
foreign-key checks. Startup stops on any failure. It never deletes or recreates
an incompatible database automatically.

The database directory must already exist and be writable only by the gateway
service account. Do not place the database on a network filesystem with unknown
locking or durability behavior.

## Backup

Use one of these procedures:

1. Stop the gateway cleanly, confirm no gateway process holds the database, and
   copy the database file as a unit.
2. While the gateway is running, use SQLite's online backup API through a
   trusted backup tool, for example the `sqlite3` shell `.backup` command.

Do not copy only the main file while the gateway is running in WAL mode. A raw
copy can omit committed records still present in the WAL.

Store backups with permissions at least as restrictive as the live database.
Record the gateway version and migration version with each backup. Test restore
regularly on an isolated regtest instance.

## Restore

1. Stop the gateway.
2. Preserve the damaged files for investigation; do not overwrite the only
   copy.
3. Restore the database into a new file owned by the gateway service account.
4. Start the same gateway version used to create the backup.
5. Require startup migration and integrity checks to pass.
6. Inspect unresolved operation and reconciliation records before enabling any
   later mutation API.

Never repair an unknown-outcome payment by deleting its idempotency record.

## Retention

`idempotency_retention_days` controls the minimum expiry assigned to terminal
idempotency and operation records. `reconciliation_retention_days` controls the
cutoff for resolved queue history. `compatibility_ttl_seconds` controls when a
backend observation must be refreshed.

Routine cleanup removes only:

- completed, failed-before-dispatch, or explicitly expired operation records
  after their expiry;
- resolved reconciliation records older than the configured cutoff;
- expired backend compatibility observations.

Reserved, dispatched, unknown-outcome, and pending reconciliation records are
retained regardless of age for operator inspection and authoritative recovery.

## Failure response

- `ReadOnly`: restore database and directory write permission; do not run with
  ephemeral fallback storage.
- `Busy`: identify the competing writer or long transaction. Do not blindly
  retry a monetary operation.
- `Migration`: preserve the database and executable versions for review. Do not
  delete SQLx migration history.
- `Integrity`: stop the gateway, preserve the files, restore a verified backup,
  and reconcile unresolved operations against LDK Server.
