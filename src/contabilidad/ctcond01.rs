use crate::contabilidad::{anexos, plan_de_cuentas, subdiarios, tipos_documento};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone, Copy)]
enum Catalogo {
    Documentos,
    Subdiarios,
    Parametros,
    OtrosImpuestos,
    MonedasReferencia,
    CuentasGasto,
}

impl Catalogo {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "documentos" => Ok(Self::Documentos),
            "subdiarios" => Ok(Self::Subdiarios),
            "parametros" => Ok(Self::Parametros),
            "otros-impuestos" => Ok(Self::OtrosImpuestos),
            "monedas-referencia" => Ok(Self::MonedasReferencia),
            "cuentas-gasto" => Ok(Self::CuentasGasto),
            _ => Err("catalog must be documentos, subdiarios, parametros, otros-impuestos, monedas-referencia, or cuentas-gasto".into()),
        }
    }

    fn headers(self) -> &'static [&'static str] {
        match self {
            Self::Documentos => &["document_type", "side"],
            Self::Subdiarios => &["subjournal"],
            Self::Parametros => &["income_tax_account", "beneficiary_annex_type"],
            Self::OtrosImpuestos | Self::CuentasGasto => &["account"],
            Self::MonedasReferencia => &["currency", "description", "account"],
        }
    }

    fn key(self) -> Option<usize> {
        match self {
            Self::Parametros => None,
            _ => Some(0),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Documentos => "non-domiciled document types",
            Self::Subdiarios => "non-domiciled purchase subjournals",
            Self::Parametros => "non-domiciled purchase settings",
            Self::OtrosImpuestos => "other-tax accounts",
            Self::MonedasReferencia => "reference currencies",
            Self::CuentasGasto => "expense accounts",
        }
    }
}

pub(crate) struct AccountRoles {
    expenses: HashSet<String>,
    other_taxes: HashSet<String>,
    income_tax: Option<String>,
}

impl AccountRoles {
    pub(crate) fn load(
        expenses_path: &Path,
        other_taxes_path: &Path,
        settings_path: &Path,
    ) -> Result<Self, Box<dyn Error>> {
        let expenses = read(Catalogo::CuentasGasto, expenses_path)?
            .into_iter()
            .map(|row| row[0].clone())
            .collect();
        let other_taxes = read(Catalogo::OtrosImpuestos, other_taxes_path)?
            .into_iter()
            .map(|row| row[0].clone())
            .collect();
        let settings = read(Catalogo::Parametros, settings_path)?;
        if settings.len() != 1 {
            return Err("non-domiciled purchase settings CSV must contain one row".into());
        }
        let income_tax = (!settings[0][0].is_empty()).then(|| settings[0][0].clone());

        Ok(Self {
            expenses,
            other_taxes,
            income_tax,
        })
    }

    pub(crate) fn validate_role(
        &self,
        role: &str,
        account: &str,
        register_type: &str,
    ) -> Result<(), Box<dyn Error>> {
        match role {
            "" if self.is_role_account(account) => {
                Err("account is configured for a CTCOND01 role and needs ctgnd_account_role".into())
            }
            "" => Ok(()),
            "non_purchase" => Ok(()),
            "acquisition" if self.expenses.contains(account) => Ok(()),
            "acquisition" => Err("account is not configured for acquisitions".into()),
            "other_concept" if self.other_taxes.contains(account) => Ok(()),
            "other_concept" => Err("account is not configured for other concepts".into()),
            "income_tax" if register_type != "S" => {
                Err("income-tax account role requires a service record".into())
            }
            "income_tax" if self.income_tax.as_deref() == Some(account) => Ok(()),
            "income_tax" => Err("account is not the configured income-tax account".into()),
            _ => Err(
                "ctgnd_account_role must be blank, non_purchase, acquisition, other_concept, or income_tax".into(),
            ),
        }
    }

    fn is_role_account(&self, account: &str) -> bool {
        self.expenses.contains(account)
            || self.other_taxes.contains(account)
            || self.income_tax.as_deref() == Some(account)
    }
}

fn validate_row(kind: Catalogo, fields: &[String], row: usize) -> Result<(), Box<dyn Error>> {
    if fields.len() != kind.headers().len() {
        return Err(format!("row {row}: expected {} fields", kind.headers().len()).into());
    }
    let required = |index: usize, label: &str| -> Result<(), Box<dyn Error>> {
        if fields[index].trim().is_empty() {
            return Err(format!("row {row}: {label} is required").into());
        }
        Ok(())
    };
    match kind {
        Catalogo::Documentos => {
            required(0, "document type")?;
            if fields[0].eq_ignore_ascii_case("FT") {
                return Err(format!("row {row}: FT is reserved for national transactions").into());
            }
            if !matches!(fields[1].as_str(), "D" | "H") {
                return Err(format!("row {row}: side must be D or H").into());
            }
        }
        Catalogo::Subdiarios => {
            required(0, "subjournal")?;
            subdiarios::validar_codigo(&fields[0])
                .map_err(|error| format!("row {row}: {error}"))?;
        }
        Catalogo::Parametros => {
            if !fields[0].trim().is_empty() {
                validate_account_code(&fields[0], row)?;
            }
            required(1, "beneficiary annex type")?;
        }
        Catalogo::OtrosImpuestos | Catalogo::CuentasGasto => {
            required(0, "account")?;
            validate_account_code(&fields[0], row)?;
        }
        Catalogo::MonedasReferencia => {
            required(0, "currency")?;
            if fields[0] != fields[0].to_uppercase() {
                return Err(format!("row {row}: currency must use uppercase letters").into());
            }
            required(1, "currency description")?;
            required(2, "account")?;
            validate_account_code(&fields[2], row)?;
        }
    }
    Ok(())
}

fn validate_account_code(value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("row {row}: account must contain digits only").into());
    }
    Ok(())
}

fn read(kind: Catalogo, path: &Path) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(kind.headers().iter().copied()) {
        return Err(format!(
            "{} columns must be {}",
            kind.name(),
            kind.headers().join(",")
        )
        .into());
    }
    let mut rows = Vec::new();
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let fields: Vec<_> = record?.iter().map(str::to_owned).collect();
        validate_row(kind, &fields, index + 2).map_err(|error| error.to_string())?;
        if let Some(key_column) = kind.key()
            && !keys.insert(fields[key_column].clone())
        {
            return Err(format!("row {}: duplicate key {}", index + 2, fields[key_column]).into());
        }
        rows.push(fields);
    }
    if matches!(kind, Catalogo::Parametros) && rows.len() > 1 {
        return Err("non-domiciled purchase settings CSV must have at most one row".into());
    }
    Ok(rows)
}

fn write(kind: Catalogo, rows: &[Vec<String>], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(kind.headers())?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn inicializar(catalog: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    write(Catalogo::parse(catalog)?, &[], out)
}

pub fn listar(
    catalog: &str,
    path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    let query = query.to_lowercase();
    let rows = read(kind, path)?
        .into_iter()
        .filter(|row| {
            query.is_empty()
                || row
                    .iter()
                    .any(|field| field.to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
    write(kind, &rows, out)
}

pub fn agregar(
    catalog: &str,
    path: &Path,
    fields: &[String],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    validate_row(kind, fields, 2)?;
    let mut rows = read(kind, path)?;
    if let Some(key_column) = kind.key() {
        if rows.iter().any(|row| row[key_column] == fields[key_column]) {
            return Err(format!("duplicate key {}", fields[key_column]).into());
        }
    } else if !rows.is_empty() {
        return Err("non-domiciled purchase settings already exist; use configurar".into());
    }
    rows.push(fields.to_vec());
    write(kind, &rows, out)
}

pub fn modificar(
    catalog: &str,
    path: &Path,
    key: &str,
    fields: &[String],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    let key_column = kind.key().ok_or("settings use configurar")?;
    validate_row(kind, fields, 2)?;
    let mut rows = read(kind, path)?;
    let index = rows
        .iter()
        .position(|row| row[key_column] == key)
        .ok_or("catalog key not found")?;
    if rows
        .iter()
        .enumerate()
        .any(|(other, row)| other != index && row[key_column] == fields[key_column])
    {
        return Err("modified key already exists".into());
    }
    rows[index] = fields.to_vec();
    write(kind, &rows, out)
}

pub fn eliminar(
    catalog: &str,
    path: &Path,
    key: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::parse(catalog)?;
    let key_column = kind.key().ok_or("settings cannot be deleted")?;
    let mut rows = read(kind, path)?;
    let index = rows
        .iter()
        .position(|row| row[key_column] == key)
        .ok_or("catalog key not found")?;
    rows.remove(index);
    write(kind, &rows, out)
}

pub fn configurar(path: &Path, fields: &[String], out: impl Write) -> Result<(), Box<dyn Error>> {
    let kind = Catalogo::Parametros;
    validate_row(kind, fields, 2)?;
    let mut rows = read(kind, path)?;
    rows.clear();
    rows.push(fields.to_vec());
    write(kind, &rows, out)
}

pub fn validar(
    documents_path: &Path,
    subjournals_path: &Path,
    settings_path: &Path,
    other_taxes_path: &Path,
    currencies_path: &Path,
    expenses_path: &Path,
    accounts_path: &Path,
    annex_types_path: &Path,
    document_types_path: &Path,
    subjournal_catalog_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let documents = read(Catalogo::Documentos, documents_path)?;
    let subjournals = read(Catalogo::Subdiarios, subjournals_path)?;
    let settings = read(Catalogo::Parametros, settings_path)?;
    let other_taxes = read(Catalogo::OtrosImpuestos, other_taxes_path)?;
    let currencies = read(Catalogo::MonedasReferencia, currencies_path)?;
    let expenses = read(Catalogo::CuentasGasto, expenses_path)?;
    let settings_count = settings.len();
    if settings_count != 1 {
        return Err("non-domiciled purchase settings must contain exactly one row".into());
    }

    let accounts = plan_de_cuentas::load_active_account_names(&fs::read(accounts_path)?)?;
    let annex_types = anexos::load_report_type_names(annex_types_path)?;
    let document_types = tipos_documento::load_names(document_types_path, "06")?;
    let subjournal_catalog = subdiarios::load_names(subjournal_catalog_path)?;

    for (index, row) in documents.iter().enumerate() {
        if !document_types.contains_key(&row[0]) {
            return Err(format!(
                "row {}: unknown Table 06 document type {}",
                index + 2,
                row[0]
            )
            .into());
        }
    }
    for (index, row) in subjournals.iter().enumerate() {
        if !subjournal_catalog.contains_key(&row[0]) {
            return Err(
                format!("row {}: unknown Table 02 subjournal {}", index + 2, row[0]).into(),
            );
        }
    }
    let settings = &settings[0];
    if !settings[0].is_empty() {
        require_account(&accounts, &settings[0], 2, "income-tax account")?;
    }
    if !annex_types.contains_key(&settings[1]) {
        return Err(format!("unknown beneficiary annex type {}", settings[1]).into());
    }
    for (label, rows, account_column) in [
        ("other-tax accounts", &other_taxes, 0),
        ("reference currencies", &currencies, 2),
        ("expense accounts", &expenses, 0),
    ] {
        for (index, row) in rows.iter().enumerate() {
            require_account(&accounts, &row[account_column], index + 2, label)?;
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["catalog", "rows", "valid"])?;
    for (catalog, count) in [
        ("documents", documents.len()),
        ("subjournals", subjournals.len()),
        ("settings", settings_count),
        ("other_taxes", other_taxes.len()),
        ("reference_currencies", currencies.len()),
        ("expense_accounts", expenses.len()),
    ] {
        writer.write_record([catalog, &count.to_string(), "S"])?;
    }
    writer.flush()?;
    Ok(())
}

fn require_account(
    accounts: &HashMap<String, String>,
    code: &str,
    row: usize,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    if !accounts.contains_key(code) {
        return Err(format!("row {row}: unknown {label} {code}").into());
    }
    Ok(())
}
