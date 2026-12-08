# Export honorarios to PLAME

```sh
contable honorarios plame inicializar > honorarios-plame.csv
```

Complete one row for each fourth-category receipt paid or credited in the
declaration period:

```csv
provider_document_type,provider_document_number,paternal_surname,maternal_surname,names,domiciled,double_tax_treaty,receipt_type,series,number,total_service_amount,issue_date,payment_date,rent_withholding,pension_regime,pension_amount
06,20123456789,Quispe,Huaman,Ana,1,0,R,E001,00000001,1000.50,2025-03-03,2025-03-10,1,2,12.50
```

Generate the two import files in an existing output directory:

```sh
mkdir -p output
contable honorarios plame generar 202503 20123456789 honorarios-plame.csv output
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

The command validates the supplied monthly rows but does not derive payment
dates, provider identities, withholding, or pension amounts from the honorarios
journal or `PLANILLA.DBF`. It preserves the supplied amount and does not convert
currencies. The Anexo 3 structure does not specify a text encoding; the command
writes UTF-8, and acceptance by the PDT PLAME importer remains unverified.
Existing output files are not replaced.
