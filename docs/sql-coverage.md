# SQL distribution coverage

The supplied post-login smoke sweep reached 12 representative SQL workflows.
This list is not a complete inventory of the SQL application. It measures only
the observed forms in `step10-sql-workflows/README.md`; the full module tree and
its entry points remain unassessed.

The 12-form probe set has 5 Rust paths in this implementation: CTMOVI02 is
shared with the existing Rust workflow, and CTMAYO40, CTDOCU30, CTBALC01, and
CTBALA07 have SQL-specific commands. That is 42% by module presence. These
reports remain partial, CTMOVI02 SQL parity is unverified, and no populated
SQL result has been compared. Module presence is not behavioral parity.

`sql-coverage.csv` tracks the probe set. Its evidence is in the supplied Concar
folder under `verification/step10-sql-workflows/`; those screenshots and logs
are not copied into this repository. A SQL Server backup or populated SQL
dataset was not supplied, so result comparison remains open.
