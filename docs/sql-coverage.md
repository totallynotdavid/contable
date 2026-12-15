# SQL distribution coverage

The supplied post-login smoke sweep reached 12 representative SQL workflows.
This list is not a complete inventory of the SQL application. It measures only
the observed forms in `step10-sql-workflows/README.md`; the full module tree and
its entry points remain unassessed.

CTMOVI03's recovered XML/PDF attachment export is a separate manual-mapped
workflow, not a thirteenth probe result. Its `consulta-sql` command applies the
recovered period, status, subjournal, document-type, and document-number
filters to CSV exports of CTCOMC, CTTABL, CPCARX, and UTFREC, then emits rows
for the existing attachment exporter. SQL Server collation, populated-result
comparison, and exact output parity remain open.

The 12-form probe set has a Rust path for every observed form. CTMOVI02 reuses
the voucher inquiry; CTTABL01, CTPRXM, CTMOVI61, CTMOVI62, CTTRI01, CTMAYO40,
CTDOCU30, CTBALC01, CTBALA07, CTGYP70, and CTFOES02 have SQL-specific
commands. Separately, CTBALC13, CTBALC14, and CTBALC18 have SQL-specific
annex/document-detail commands. CTBALC16 has a SQL-specific voucher-detail
command, and CTBALC17 reads its selected line detail.
That is 100% by module presence only. These workflows remain partial, CTMOVI02
SQL parity is unverified, and no populated SQL result has been compared. Module
presence is not behavioral parity.

`sql-coverage.csv` tracks the probe set. Its evidence is in the supplied Concar
folder under `verification/step10-sql-workflows/`; those screenshots and logs
are not copied into this repository. A SQL Server backup or populated SQL
dataset was not supplied, so result comparison remains open.
