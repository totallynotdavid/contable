# SQL distribution coverage

The supplied post-login smoke sweep reached 12 representative SQL workflows.
This list is not a complete inventory of the SQL application. It measures only
the observed forms in `step10-sql-workflows/README.md`; the full module tree and
its entry points remain unassessed.

The 12-form probe set has 11 Rust paths in this implementation. CTMOVI02 reuses
the voucher inquiry; CTTABL01, CTPRXM, CTMOVI61, CTMOVI62, CTMAYO40, CTDOCU30,
CTBALC01, CTBALA07, CTGYP70, and CTFOES02 have SQL-specific commands.
That is about 92% by module presence. These workflows remain partial, CTMOVI02
SQL parity is unverified, and no populated SQL result has been compared. Module
presence is not behavioral parity.

`sql-coverage.csv` tracks the probe set. Its evidence is in the supplied Concar
folder under `verification/step10-sql-workflows/`; those screenshots and logs
are not copied into this repository. A SQL Server backup or populated SQL
dataset was not supplied, so result comparison remains open.
