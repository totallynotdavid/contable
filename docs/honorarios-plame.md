# Export honorarios to PLAME

The SQL menu module CTCUAR01 exposes the same reviewed CSV workflow under its
legacy name. Replace `honorarios plame` with `ctcuar01` in the commands below.
For example:

```sh
contable ctcuar01 inicializar > honorarios-plame.csv
contable ctcuar01 generar 202503 20123456789 honorarios-plame.csv output
```

```sh
contable honorarios plame inicializar > honorarios-plame.csv
```

Complete one row for each fourth-category receipt paid or credited in the
declaration period:

```csv
provider_document_type,provider_document_number,paternal_surname,maternal_surname,names,domiciled,double_tax_treaty,receipt_type,series,number,total_service_amount,issue_date,payment_date,rent_withholding,pension_regime,pension_amount
06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000001,1000.50,2025-03-03,2025-03-10,1,2,12.50
```

Maintain reviewed provider and receipt rows with CSV commands:

```sh
contable honorarios plame listar honorarios-plame.csv
contable honorarios plame consultar honorarios-plame.csv 06 20123456789
contable honorarios plame agregar honorarios-plame.csv ENTRY.csv \
  > honorarios-plame-next.csv
contable honorarios plame modificar honorarios-plame.csv \
  06 20123456789 R E001 00000001 ENTRY.csv > honorarios-plame-next.csv
contable honorarios plame modificar-proveedor honorarios-plame.csv \
  06 20123456789 PROVIDER.csv > honorarios-plame-next.csv
contable honorarios plame eliminar honorarios-plame.csv \
  06 20123456789 R E001 00000001 > honorarios-plame-next.csv
contable honorarios plame eliminar-proveedor honorarios-plame.csv \
  06 20123456789 > honorarios-plame-next.csv
```

`ENTRY.csv` contains one row with the full 16-column schema above. `agregar`
adds a provider with their first receipt or adds another receipt. `modificar`
replaces one receipt and requires its provider and receipt identity to remain
the same. Use `-` for blank series or number when the receipt type permits
them. `PROVIDER.csv` contains one row with these columns:

```csv
paternal_surname,maternal_surname,names,domiciled,double_tax_treaty
Quispe,Huaman,Ana,1,0
```

`modificar-proveedor` updates that provider on every receipt row. `eliminar`
removes one receipt. `eliminar-proveedor` removes all of that provider's rows.
A provider with no remaining receipts is omitted from the generated files. The
commands validate the complete input and keep one payment month per file. They
write the replacement CSV to standard output. Write it to a different file and
replace the source only after the command succeeds.

Build a review list of receipts whose payable balance reaches zero in a month:

```sh
contable honorarios plame candidatos 202503 states.csv journal.csv accounts.csv \
  honorarios.csv honorarios-archive-all-months.csv > paid-candidates.csv
```

Pass a combined CTHONO01 archive containing receipt rows from all issue months.
The command matches an archive row to finalized journal movements by provider
annex, currency, document type, series, number, and issue date. If the primary
document reference does not match, it tries document-reference-2 type, number,
and date, and accepts that match only when those fields identify one archive
receipt without using a series. It lists a row when the configured payable
account's balance reaches zero in the selected month. The output includes the
settlement voucher key so the payment can be reviewed before its details are
entered in the PLAME file. The recovered module name accepts the same arguments:

```sh
contable cthono04 candidatos 202503 states.csv journal.csv accounts.csv \
  honorarios.csv honorarios-archive-all-months.csv > paid-candidates.csv
```

This report does not generate PLAME input rows. Review the matching voucher:
the source data does not distinguish a payment from another posting that clears
the payable balance. It includes finalized vouchers only. If document-reference-2
matches several archived receipt series, the command stops with an ambiguity
error. It also stops when one receipt appears in multiple configured payable
accounts because their combined balance rule is not established. Fill provider
tax status, withholding, pension data, and total service amount in the reviewed
PLAME CSV.

Generate the two import files in an existing output directory:

```sh
mkdir -p output
contable honorarios plame generar 202503 20123456789 honorarios-plame.csv output
```

The recovered CTHONO04 menu entry exposes the same generation command under its
legacy module name:

```sh
contable cthono04 generar 202503 20123456789 honorarios-plame.csv output
```

For that row, the command writes:

```text
output/060120250320123456789.ps4
06|20123456789|Quispe|Huaman|Ana|1|0

output/060120250320123456789.4ta
06|20123456789|R|E001|00000001|1000.50|03/03/2025|10/03/2025|1|2|12.50
```

The `.ps4` row contains provider document type and number, surnames, names,
domicile status, and double-tax-treaty code. The `.4ta` row contains provider
identity, receipt type, series and number, service amount, issue and payment
dates, fourth-category withholding indicator, pension regime, and pension
amount. Both files use pipe-separated fields and omit headers, matching SUNAT's
[Anexo 3 import structures](https://orientacion.sunat.gob.pe/3236-anexos-tablas-parametricas-tabla-22),
structures 7 and 20. The payment date must be in the selected month and cannot
precede the issue date. SUNAT includes providers paid or credited during the
declaration period, whether or not withholding applies
([PLAME frequently asked questions](https://orientacion.sunat.gob.pe/3246-05-preguntas-frecuentes-pdt-plame)).

The input repeats provider data on each receipt row. Rows for one provider
must use the same document type, number, names, domicile status, and treaty
code. The command rejects duplicate receipt references and writes one `.ps4`
row per provider with a receipt in the selected month. Receipt types are `R`
(honorarios), `N` (credit note), `D` (diet), and `O` (other). Series and number
are required for `R` and `N`.

Provider document types use Table 3's provider entries: `1`, `4`, `06`, and
`7`. Type `11` is disabled. A domiciled provider must use document type `06`.
The double-tax-treaty code must be `0` through `8` from Table 25. Dates in the
input use `YYYY-MM-DD`; the output uses `dd/mm/yyyy`. Amounts must be
non-negative, with at most 12 integer digits and two decimal places. Pension
amounts allow at most seven integer digits and two decimal places. Pension
regime `1` or `2` requires an amount. Regime `3` requires an empty amount.

The PLAME generator validates the supplied monthly rows but does not derive
provider tax status, withholding, pension amounts, or total service amounts from
the honorarios journal or `PLANILLA.DBF`. It preserves the supplied amount and
does not convert currencies. The Anexo 3 structure does not specify a text
encoding; the command writes UTF-8, and acceptance by the PDT PLAME importer
remains unverified. Existing output files are not replaced. CTCUAR01's automatic
paid-receipt selection, `PLANILLA.DBF` address lookup, Libro 4.1 output, and
exact legacy screen and file parity remain unimplemented or unverified. The
fixed SUNAT text files do not contain a partial-parity marker; these limits are
documented here.
