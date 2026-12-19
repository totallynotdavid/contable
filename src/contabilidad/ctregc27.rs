use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{self, column};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const SUBJOURNAL_COLUMNS: [&str; 4] = [
    "subjournal",
    "purchase_column",
    "pdb_destination",
    "external_purchase",
];
const UNAFFECTED_COLUMNS: [&str; 1] = ["account"];
const CASH_DOCUMENT_TYPE_COLUMNS: [&str; 1] = ["document_type"];
const NORMAL_RECALCULATION_CAP: i128 = 1_000;
const JOURNAL_COLUMNS: [&str; 32] = [
    "date",
    "subjournal",
    "voucher",
    "currency",
    "account",
    "amount",
    "cash_purchase_register_column",
    "annex",
    "document_type",
    "document_number",
    "document_date",
    "reference_annex",
    "payment_method",
    "purchase_ruc",
    "purchase_provider_name",
    "purchase_document_type",
    "purchase_document_number",
    "purchase_document_date",
    "purchase_due_date",
    "purchase_net_amount",
    "purchase_igv_amount",
    "purchase_igv_rate",
    "purchase_isc_amount",
    "purchase_total_amount",
    "purchase_deduction_number",
    "purchase_deduction_date",
    "purchase_deduction_amount",
    "cash_purchase_taxable_base",
    "cash_purchase_unaffected_base",
    "cash_purchase_subtotal",
    "cash_purchase_perception",
    "cash_purchase_total_paid",
];
pub(crate) const REGISTER_COLUMNS: [&str; 35] = [
    "record_type",
    "parity",
    "month",
    "recalculation",
    "source",
    "voucher_date",
    "subjournal",
    "voucher",
    "purchase_column",
    "currency",
    "provider",
    "ruc",
    "provider_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "taxable_base",
    "unaffected_base",
    "igv_rate",
    "igv_amount",
    "isc_amount",
    "perception_amount",
    "total_amount",
    "reference_annex",
    "deduction_number",
    "deduction_date",
    "deduction_amount",
    "payment_method",
    "external_purchase",
    "external_service_document_number",
    "pdb_destination",
    "other_taxes_amount",
    "icbper_amount",
    "other_tax_amount",
];
const OPTIONAL_JOURNAL_COLUMNS: [&str; 3] = [
    "cash_purchase_icbper_amount",
    "cash_purchase_other_tax_amount",
    "cash_purchase_provider",
];

type Indexes = HashMap<&'static str, usize>;
type VoucherKey = (String, String, String);
type DocumentKey = (String, String, String, String, String, String);

#[derive(Clone, Copy)]
enum Recalculation {
    SinRecalculo,
    Normal,
    Ajustado { max_adjustment: i128 },
}

impl Recalculation {
    fn parse(mode: &str, adjustment: Option<&str>) -> Result<Self, Box<dyn Error>> {
        match (mode, adjustment) {
            ("sin-recalculo", None) => Ok(Self::SinRecalculo),
            ("sin-recalculo", Some(_)) => {
                Err("sin-recalculo does not accept CENTAVOS_AJUSTE".into())
            }
            ("normal", None) => Ok(Self::Normal),
            ("normal", Some(_)) => Err("normal does not accept CENTAVOS_AJUSTE".into()),
            ("ajustado", Some(value)) => {
                let max_adjustment = cents(value)?;
                if max_adjustment < 0 {
                    return Err("CENTAVOS_AJUSTE must not be negative".into());
                }
                Ok(Self::Ajustado { max_adjustment })
            }
            ("ajustado", None) => Err("ajustado requires CENTAVOS_AJUSTE".into()),
            _ => Err("recalculation must be normal, sin-recalculo, or ajustado".into()),
        }
    }

    fn label(self) -> String {
        match self {
            Self::SinRecalculo => "sin-recalculo".to_owned(),
            Self::Normal => "normal".to_owned(),
            Self::Ajustado { max_adjustment } => {
                format!("ajustado:{}", money(max_adjustment))
            }
        }
    }

    fn apply(self, amounts: &mut MontosCompra) -> Result<(), Box<dyn Error>> {
        let max_adjustment = match self {
            Self::SinRecalculo => return Ok(()),
            Self::Normal => NORMAL_RECALCULATION_CAP,
            Self::Ajustado { max_adjustment } => max_adjustment,
        };
        if amounts.unaffected_base <= 0 {
            return Ok(());
        }
        let transferred = amounts.unaffected_base.min(max_adjustment);
        amounts.taxable_base = amounts
            .taxable_base
            .checked_add(transferred)
            .ok_or("purchase taxable base overflow")?;
        amounts.unaffected_base = amounts
            .unaffected_base
            .checked_sub(transferred)
            .ok_or("purchase unaffected base underflow")?;
        Ok(())
    }
}

struct JournalSchema {
    indexes: Indexes,
    field_count: usize,
    deleted_column: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Compra {
    pub(crate) source: &'static str,
    pub(crate) voucher_date: String,
    pub(crate) subjournal: String,
    pub(crate) voucher: String,
    pub(crate) purchase_column: String,
    pub(crate) currency: String,
    pub(crate) provider: String,
    pub(crate) ruc: String,
    pub(crate) provider_name: String,
    pub(crate) document_type: String,
    pub(crate) document_number: String,
    pub(crate) document_date: String,
    pub(crate) due_date: String,
    pub(crate) taxable_base: i128,
    pub(crate) unaffected_base: i128,
    pub(crate) igv_rate: String,
    pub(crate) igv_amount: i128,
    pub(crate) isc_amount: i128,
    pub(crate) perception_amount: i128,
    pub(crate) other_taxes_amount: i128,
    pub(crate) icbper_amount: i128,
    pub(crate) other_tax_amount: i128,
    pub(crate) total_amount: i128,
    pub(crate) reference_annex: String,
    pub(crate) deduction_number: String,
    pub(crate) deduction_date: String,
    pub(crate) deduction_amount: i128,
    pub(crate) payment_method: String,
    pub(crate) external_purchase: String,
    pub(crate) pdb_destination: String,
}

impl Compra {
    fn key(&self) -> DocumentKey {
        document_key(
            &self.voucher_date,
            &self.subjournal,
            &self.voucher,
            &self.provider,
            &self.document_type,
            &self.document_number,
        )
    }

    fn write(
        &self,
        month: &str,
        recalculation: &str,
        writer: &mut csv::Writer<Vec<u8>>,
    ) -> Result<(), Box<dyn Error>> {
        writer.write_record([
            "purchase",
            "partial",
            month,
            recalculation,
            self.source,
            self.voucher_date.as_str(),
            self.subjournal.as_str(),
            self.voucher.as_str(),
            self.purchase_column.as_str(),
            self.currency.as_str(),
            self.provider.as_str(),
            self.ruc.as_str(),
            self.provider_name.as_str(),
            self.document_type.as_str(),
            self.document_number.as_str(),
            self.document_date.as_str(),
            self.due_date.as_str(),
            money(self.taxable_base).as_str(),
            money(self.unaffected_base).as_str(),
            self.igv_rate.as_str(),
            money(self.igv_amount).as_str(),
            money(self.isc_amount).as_str(),
            money(self.perception_amount).as_str(),
            money(self.total_amount).as_str(),
            self.reference_annex.as_str(),
            self.deduction_number.as_str(),
            self.deduction_date.as_str(),
            money(self.deduction_amount).as_str(),
            self.payment_method.as_str(),
            self.external_purchase.as_str(),
            "",
            self.pdb_destination.as_str(),
            money(self.other_taxes_amount).as_str(),
            money(self.icbper_amount).as_str(),
            money(self.other_tax_amount).as_str(),
        ])?;
        Ok(())
    }
}

#[derive(Clone, Default)]
struct SubdiarioCompra {
    purchase_column: String,
    pdb_destination: String,
    external_purchase: String,
}

struct MontosCompra {
    taxable_base: i128,
    unaffected_base: i128,
    igv: i128,
    perception: i128,
    other_taxes: i128,
    icbper: i128,
    other_tax: i128,
    total: i128,
}

pub fn generar(
    journal_path: &Path,
    subjournals_path: &Path,
    unaffected_accounts_path: &Path,
    month: &str,
    currency: &str,
    recalculation: &str,
    adjustment: Option<&str>,
    cash_document_types_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let recalculation = Recalculation::parse(recalculation, adjustment)?;

    let subjournals = leer_subdiarios(subjournals_path)?;
    let unaffected_accounts = leer_cuentas_inafectas(unaffected_accounts_path)?;
    let cash_document_types = cash_document_types_path
        .map(leer_documentos_contado)
        .transpose()?;
    let journal = fs::read(journal_path)?;
    let schema = indexar_journal(&journal)?;
    let cash_vouchers = vouchers_contado(&journal, &schema, month, currency)?;
    let unaffected_bases = bases_inafectas(
        &journal,
        &schema,
        month,
        currency,
        &cash_vouchers,
        &unaffected_accounts,
    )?;
    let purchases = compras_mes(
        &journal,
        &schema,
        month,
        currency,
        &subjournals,
        &cash_vouchers,
        &unaffected_bases,
        recalculation,
        cash_document_types.as_ref(),
    )?;
    escribir_registro(month, &recalculation.label(), &purchases, &mut out)
}

pub(crate) fn compras_contado(
    journal_path: &Path,
    month: &str,
    date_basis: &str,
) -> Result<Vec<Compra>, Box<dyn Error>> {
    let journal = fs::read(journal_path)?;
    let schema = indexar_journal(&journal)?;
    let unaffected_bases = BTreeMap::new();
    let config = SubdiarioCompra::default();
    let mut purchases = BTreeMap::new();
    let mut reader = csv::Reader::from_reader(journal.as_slice());
    reader.headers()?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        validar_largo(&row, schema.field_count, row_number)?;
        if vouchers::journal_row_is_deleted(&row, schema.deleted_column, row_number)?
            || row[schema.indexes["cash_purchase_register_column"]].is_empty()
        {
            continue;
        }
        let selection_date = match date_basis {
            "documento" => nonempty_or(
                &row[schema.indexes["purchase_document_date"]],
                &row[schema.indexes["document_date"]],
            ),
            "comprobante" => row[schema.indexes["date"]].to_owned(),
            _ => return Err("date basis must be documento or comprobante".into()),
        };
        if selection_date.get(..7) != Some(month) {
            continue;
        }
        validar_fecha_voucher(&row, &schema.indexes, row_number)?;
        let purchase = Compra::from_row(
            &row,
            &schema.indexes,
            &config,
            row[schema.indexes["cash_purchase_register_column"]].to_owned(),
            true,
            &unaffected_bases,
            Recalculation::SinRecalculo,
            row_number,
        )?;
        match purchases.entry(purchase.key()) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(purchase);
            }
            std::collections::btree_map::Entry::Occupied(entry) if entry.get() == &purchase => {}
            std::collections::btree_map::Entry::Occupied(_) => {
                return Err(format!(
                    "row {row_number}: repeated cash-purchase document has inconsistent register data"
                )
                .into());
            }
        }
    }
    Ok(purchases.into_values().collect())
}

fn indexar_journal(data: &[u8]) -> Result<JournalSchema, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut unique = HashSet::new();
    for name in &headers {
        if name.is_empty() || !unique.insert(name) {
            return Err("journal headers must be nonempty and unique".into());
        }
    }
    let mut indexes = HashMap::new();
    for name in JOURNAL_COLUMNS {
        indexes.insert(name, column(&headers, name)?);
    }
    for name in OPTIONAL_JOURNAL_COLUMNS {
        if let Some(index) = headers.iter().position(|header| header == name) {
            indexes.insert(name, index);
        }
    }
    Ok(JournalSchema {
        indexes,
        field_count: headers.len(),
        deleted_column: headers.iter().position(|header| header == "_deleted"),
    })
}

fn vouchers_contado(
    data: &[u8],
    schema: &JournalSchema,
    month: &str,
    currency: &str,
) -> Result<HashSet<VoucherKey>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    reader.headers()?;
    let mut vouchers = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        validar_largo(&row, schema.field_count, row_number)?;
        if vouchers::journal_row_is_deleted(&row, schema.deleted_column, row_number)? {
            continue;
        }
        if row[schema.indexes["date"]].get(..7) != Some(month)
            || row[schema.indexes["currency"]] != *currency
        {
            continue;
        }
        validar_fecha_voucher(&row, &schema.indexes, row_number)?;
        if !row[schema.indexes["cash_purchase_register_column"]].is_empty() {
            vouchers.insert(voucher_key(&row, &schema.indexes));
        }
    }
    Ok(vouchers)
}

fn bases_inafectas(
    data: &[u8],
    schema: &JournalSchema,
    month: &str,
    currency: &str,
    cash_vouchers: &HashSet<VoucherKey>,
    unaffected_accounts: &HashSet<String>,
) -> Result<BTreeMap<DocumentKey, i128>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    reader.headers()?;
    let mut bases: BTreeMap<DocumentKey, i128> = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        validar_largo(&row, schema.field_count, row_number)?;
        if vouchers::journal_row_is_deleted(&row, schema.deleted_column, row_number)? {
            continue;
        }
        let indexes = &schema.indexes;
        if row[indexes["date"]].get(..7) != Some(month) || row[indexes["currency"]] != *currency {
            continue;
        }
        validar_fecha_voucher(&row, indexes, row_number)?;
        if cash_vouchers.contains(&voucher_key(&row, indexes))
            || !row[indexes["cash_purchase_register_column"]].is_empty()
            || row[indexes["purchase_document_number"]].is_empty()
            || !unaffected_accounts.contains(&row[indexes["account"]])
        {
            continue;
        }
        let key = document_key(
            &row[indexes["date"]],
            &row[indexes["subjournal"]],
            &row[indexes["voucher"]],
            &row[indexes["annex"]],
            &row[indexes["purchase_document_type"]],
            &row[indexes["purchase_document_number"]],
        );
        let amount = amount_at(&row, indexes["amount"], row_number)?;
        let base = bases.entry(key).or_default();
        *base = base
            .checked_add(amount)
            .ok_or("unaffected amount total overflow")?;
    }
    Ok(bases)
}

fn compras_mes(
    data: &[u8],
    schema: &JournalSchema,
    month: &str,
    currency: &str,
    subjournals: &HashMap<String, SubdiarioCompra>,
    cash_vouchers: &HashSet<VoucherKey>,
    unaffected_bases: &BTreeMap<DocumentKey, i128>,
    recalculation: Recalculation,
    cash_document_types: Option<&HashSet<String>>,
) -> Result<BTreeMap<DocumentKey, Compra>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    reader.headers()?;
    let mut purchases = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        validar_largo(&row, schema.field_count, row_number)?;
        if vouchers::journal_row_is_deleted(&row, schema.deleted_column, row_number)? {
            continue;
        }
        let indexes = &schema.indexes;
        if row[indexes["date"]].get(..7) != Some(month) || row[indexes["currency"]] != *currency {
            continue;
        }
        let is_cash = !row[indexes["cash_purchase_register_column"]].is_empty();
        if is_cash
            && cash_document_types.is_some_and(|types| {
                let document_type = nonempty_or(
                    &row[indexes["purchase_document_type"]],
                    &row[indexes["document_type"]],
                );
                !types.contains(&document_type)
            })
        {
            continue;
        }
        if !is_cash && cash_vouchers.contains(&voucher_key(&row, indexes)) {
            continue;
        }
        if !is_cash && row[indexes["purchase_document_number"]].is_empty() {
            continue;
        }
        validar_fecha_voucher(&row, indexes, row_number)?;
        let config = subjournals
            .get(&row[indexes["subjournal"]])
            .ok_or_else(|| {
                format!(
                    "row {row_number}: subjournal {} is missing from purchase-subjournals.csv",
                    &row[indexes["subjournal"]]
                )
            })?;
        let purchase_column = if is_cash {
            row[indexes["cash_purchase_register_column"]].to_owned()
        } else {
            config.purchase_column.clone()
        };
        if purchase_column.is_empty() {
            continue;
        }
        let purchase = Compra::from_row(
            &row,
            indexes,
            config,
            purchase_column,
            is_cash,
            unaffected_bases,
            recalculation,
            row_number,
        )?;
        match purchases.entry(purchase.key()) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(purchase);
            }
            std::collections::btree_map::Entry::Occupied(entry) if entry.get() == &purchase => {}
            std::collections::btree_map::Entry::Occupied(_) => {
                return Err(format!(
                    "row {row_number}: repeated purchase document has inconsistent register data"
                )
                .into());
            }
        }
    }
    Ok(purchases)
}

impl Compra {
    fn from_row(
        row: &csv::StringRecord,
        indexes: &Indexes,
        config: &SubdiarioCompra,
        purchase_column: String,
        is_cash: bool,
        unaffected_bases: &BTreeMap<DocumentKey, i128>,
        recalculation: Recalculation,
        row_number: usize,
    ) -> Result<Self, Box<dyn Error>> {
        if !matches!(&row[indexes["currency"]], "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        let provider = indexes
            .get("cash_purchase_provider")
            .map(|index| &row[*index])
            .filter(|provider| !provider.is_empty())
            .unwrap_or_else(|| &row[indexes["annex"]])
            .to_owned();
        let document_type = nonempty_or(
            &row[indexes["purchase_document_type"]],
            &row[indexes["document_type"]],
        );
        let document_number = nonempty_or(
            &row[indexes["purchase_document_number"]],
            &row[indexes["document_number"]],
        );
        let document_date = nonempty_or(
            &row[indexes["purchase_document_date"]],
            &row[indexes["document_date"]],
        );
        if provider.is_empty()
            || document_type.is_empty()
            || document_number.is_empty()
            || !fecha_valida(&document_date)
        {
            return Err(format!("row {row_number}: incomplete purchase document identity").into());
        }
        let due_date = row[indexes["purchase_due_date"]].to_owned();
        if !due_date.is_empty() && !fecha_valida(&due_date) {
            return Err(format!("row {row_number}: invalid purchase due date").into());
        }
        let mut amounts = if is_cash {
            MontosCompra::contado(row, indexes, row_number)?
        } else {
            let key = document_key(
                &row[indexes["date"]],
                &row[indexes["subjournal"]],
                &row[indexes["voucher"]],
                &provider,
                &document_type,
                &document_number,
            );
            MontosCompra::provision(
                row,
                indexes,
                unaffected_bases.get(&key).copied().unwrap_or_default(),
                row_number,
            )?
        };
        recalculation.apply(&mut amounts)?;
        Ok(Self {
            source: if is_cash { "contado" } else { "provision" },
            voucher_date: row[indexes["date"]].to_owned(),
            subjournal: row[indexes["subjournal"]].to_owned(),
            voucher: row[indexes["voucher"]].to_owned(),
            purchase_column,
            currency: row[indexes["currency"]].to_owned(),
            provider,
            ruc: row[indexes["purchase_ruc"]].to_owned(),
            provider_name: row[indexes["purchase_provider_name"]].to_owned(),
            document_type,
            document_number,
            document_date,
            due_date,
            taxable_base: amounts.taxable_base,
            unaffected_base: amounts.unaffected_base,
            igv_rate: row[indexes["purchase_igv_rate"]].to_owned(),
            igv_amount: amounts.igv,
            isc_amount: amount_at(row, indexes["purchase_isc_amount"], row_number)?,
            perception_amount: amounts.perception,
            other_taxes_amount: amounts.other_taxes,
            icbper_amount: amounts.icbper,
            other_tax_amount: amounts.other_tax,
            total_amount: amounts.total,
            reference_annex: row[indexes["reference_annex"]].to_owned(),
            deduction_number: row[indexes["purchase_deduction_number"]].to_owned(),
            deduction_date: row[indexes["purchase_deduction_date"]].to_owned(),
            deduction_amount: amount_at(row, indexes["purchase_deduction_amount"], row_number)?,
            payment_method: row[indexes["payment_method"]].to_owned(),
            external_purchase: config.external_purchase.clone(),
            pdb_destination: config.pdb_destination.clone(),
        })
    }
}

impl MontosCompra {
    fn contado(
        row: &csv::StringRecord,
        indexes: &Indexes,
        row_number: usize,
    ) -> Result<Self, Box<dyn Error>> {
        let taxable_base = amount_at(row, indexes["cash_purchase_taxable_base"], row_number)?;
        let unaffected_base = amount_at(row, indexes["cash_purchase_unaffected_base"], row_number)?;
        let subtotal = amount_at(row, indexes["cash_purchase_subtotal"], row_number)?;
        let igv = subtotal
            .checked_sub(taxable_base)
            .and_then(|value| value.checked_sub(unaffected_base))
            .filter(|value| *value >= 0)
            .ok_or_else(|| format!("row {row_number}: purchase subtotal is below its bases"))?;
        let perception = amount_at(row, indexes["cash_purchase_perception"], row_number)?;
        let icbper = optional_amount_at(row, indexes, "cash_purchase_icbper_amount", row_number)?;
        let other_tax =
            optional_amount_at(row, indexes, "cash_purchase_other_tax_amount", row_number)?;
        let other_taxes = icbper
            .checked_add(other_tax)
            .ok_or("other purchase taxes overflow")?;
        let total = amount_at(row, indexes["cash_purchase_total_paid"], row_number)?;
        if total
            != subtotal
                .checked_add(perception)
                .and_then(|value| value.checked_add(other_taxes))
                .ok_or("purchase total overflow")?
        {
            return Err(format!(
                "row {row_number}: cash-purchase total does not equal subtotal plus perception and other taxes"
            )
            .into());
        }
        Ok(Self {
            taxable_base,
            unaffected_base,
            igv,
            perception,
            other_taxes,
            icbper,
            other_tax,
            total,
        })
    }

    fn provision(
        row: &csv::StringRecord,
        indexes: &Indexes,
        unaffected_base: i128,
        row_number: usize,
    ) -> Result<Self, Box<dyn Error>> {
        let net = amount_at(row, indexes["purchase_net_amount"], row_number)?;
        let taxable_base = net
            .checked_sub(unaffected_base)
            .filter(|value| *value >= 0)
            .ok_or_else(|| {
                format!("row {row_number}: unaffected base exceeds purchase net amount")
            })?;
        let igv = amount_at(row, indexes["purchase_igv_amount"], row_number)?;
        let isc = amount_at(row, indexes["purchase_isc_amount"], row_number)?;
        let total = amount_at(row, indexes["purchase_total_amount"], row_number)?;
        let expected = net
            .checked_add(igv)
            .and_then(|value| value.checked_add(isc))
            .ok_or("purchase total overflow")?;
        if total != expected {
            return Err(format!(
                "row {row_number}: purchase total does not equal net plus IGV and ISC"
            )
            .into());
        }
        Ok(Self {
            taxable_base,
            unaffected_base,
            igv,
            perception: 0,
            other_taxes: 0,
            icbper: 0,
            other_tax: 0,
            total,
        })
    }
}

fn escribir_registro(
    month: &str,
    recalculation: &str,
    purchases: &BTreeMap<DocumentKey, Compra>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(REGISTER_COLUMNS)?;
    for purchase in purchases.values() {
        purchase.write(month, recalculation, &mut writer)?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn leer_subdiarios(path: &Path) -> Result<HashMap<String, SubdiarioCompra>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(SUBJOURNAL_COLUMNS) {
        return Err(format!(
            "purchase subjournals columns must be {}",
            SUBJOURNAL_COLUMNS.join(",")
        )
        .into());
    }
    let mut subjournals = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != SUBJOURNAL_COLUMNS.len() {
            return Err(format!(
                "purchase subjournals row {} has the wrong number of fields",
                index + 2
            )
            .into());
        }
        if row[0].is_empty() || row[1].is_empty() || !matches!(&row[3], "S" | "N") {
            return Err(format!(
                "purchase subjournals row {} has an invalid code, column, or external flag",
                index + 2
            )
            .into());
        }
        let value = SubdiarioCompra {
            purchase_column: row[1].to_owned(),
            pdb_destination: row[2].to_owned(),
            external_purchase: row[3].to_owned(),
        };
        if subjournals.insert(row[0].to_owned(), value).is_some() {
            return Err(format!("purchase subjournals has duplicate code {}", &row[0]).into());
        }
    }
    Ok(subjournals)
}

fn leer_cuentas_inafectas(path: &Path) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(UNAFFECTED_COLUMNS) {
        return Err("unaffected accounts columns must be account".into());
    }
    let mut accounts = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != 1
            || row[0].is_empty()
            || row[0].len() > 8
            || !row[0].bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(format!(
                "unaffected accounts row {} has an invalid account",
                index + 2
            )
            .into());
        }
        if !accounts.insert(row[0].to_owned()) {
            return Err(format!("unaffected accounts has duplicate code {}", &row[0]).into());
        }
    }
    Ok(accounts)
}

fn leer_documentos_contado(path: &Path) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(CASH_DOCUMENT_TYPE_COLUMNS) {
        return Err("cash-purchase document type columns must be document_type".into());
    }
    let mut document_types = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let document_type = row.get(0).unwrap_or_default();
        if row.len() != 1
            || document_type.is_empty()
            || document_type.len() > 2
            || !document_type
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric())
        {
            return Err(format!(
                "cash-purchase document types row {} has an invalid code",
                index + 2
            )
            .into());
        }
        if !document_types.insert(document_type.to_owned()) {
            return Err(
                format!("cash-purchase document types has duplicate code {document_type}").into(),
            );
        }
    }
    Ok(document_types)
}

fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !fecha_valida(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM month".into());
    }
    Ok(())
}

fn validar_fecha_voucher(
    row: &csv::StringRecord,
    indexes: &Indexes,
    number: usize,
) -> Result<(), Box<dyn Error>> {
    if !fecha_valida(&row[indexes["date"]]) {
        return Err(format!("row {number}: invalid voucher date").into());
    }
    Ok(())
}

fn validar_largo(
    row: &csv::StringRecord,
    expected: usize,
    number: usize,
) -> Result<(), Box<dyn Error>> {
    if row.len() != expected {
        return Err(format!("row {number}: journal row has the wrong number of columns").into());
    }
    Ok(())
}

fn fecha_valida(value: &str) -> bool {
    crate::contabilidad::comprobantes::valid_date(value)
}

fn amount_at(row: &csv::StringRecord, index: usize, number: usize) -> Result<i128, Box<dyn Error>> {
    if row[index].is_empty() {
        Ok(0)
    } else {
        cents(&row[index]).map_err(|error| format!("row {number}: invalid amount: {error}").into())
    }
}

fn optional_amount_at(
    row: &csv::StringRecord,
    indexes: &Indexes,
    field: &'static str,
    number: usize,
) -> Result<i128, Box<dyn Error>> {
    match indexes.get(field) {
        Some(index) => amount_at(row, *index, number),
        None => Ok(0),
    }
}

fn nonempty_or(primary: &str, fallback: &str) -> String {
    if primary.is_empty() {
        fallback.to_owned()
    } else {
        primary.to_owned()
    }
}

fn voucher_key(row: &csv::StringRecord, indexes: &Indexes) -> VoucherKey {
    (
        row[indexes["date"]].to_owned(),
        row[indexes["subjournal"]].to_owned(),
        row[indexes["voucher"]].to_owned(),
    )
}

fn document_key(
    date: &str,
    subjournal: &str,
    voucher: &str,
    provider: &str,
    document_type: &str,
    document_number: &str,
) -> DocumentKey {
    (
        date.to_owned(),
        subjournal.to_owned(),
        voucher.to_owned(),
        provider.to_owned(),
        document_type.to_owned(),
        document_number.to_owned(),
    )
}
