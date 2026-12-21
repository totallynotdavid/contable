use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctplan07-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPLAN07 fixture directory: {error}"),
        }
    }
}

#[test]
fn ctplan07_emits_accounts_for_the_selected_format_table() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let formats = dir.join("formats.csv");
    let accounts_data = concat!(
        "code,name,type,balance_sheet_format,annex_type,requires_cost_center\n",
        "200,Pasivo,P,2,P,false\n",
        "601,Costo,G,,C1,true\n",
        "100,Caja,A,1,0,false\n",
        "300,Sin formato,A,,,false\n",
    );
    let formats_data = "table,code,name\n10,1,Activo\n10,2,Pasivo\n";
    fs::write(&accounts, accounts_data).unwrap();
    fs::write(&formats, formats_data).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan07"])
        .arg(&accounts)
        .arg(&formats)
        .args(["10", "resumidos"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "code,name,type,format_code,format_name,annex_type,requires_cost_center\n",
            "100,Caja,A,1,Activo,0,false\n",
            "200,Pasivo,P,2,Pasivo,P,false\n",
        )
    );
    assert_eq!(fs::read_to_string(&accounts).unwrap(), accounts_data);
    assert_eq!(fs::read_to_string(&formats).unwrap(), formats_data);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ctplan07_complete_route_renders_account_fields_and_partial_parity() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let formats = dir.join("formats.csv");
    let report_data = dir.join("report-data.csv");
    let pdf = dir.join("report.pdf");
    let accounts_data = concat!(
        "code,name,type,balance_sheet_format,annex_type,requires_cost_center,balance_level,reference_annex_type,requires_document_reference,requires_due_date,requires_area,reference_currency,requires_document_reference_2,bank_reconciliation,inflation_adjustment,requires_payment_method,tax_rate_type,registration_mode,debit_destination,credit_destination\n",
        "200,Pasivo,P,2,P,false,3,V,true,true,true,US,true,true,true,true,2,A,601,701\n",
        "100,Caja,A,1,0,false,1,,false,false,false,MN,false,false,false,false,1,M,,\n",
    );
    let formats_data = "table,code,name\n10,2,Pasivo\n10,1,Activo\n";
    fs::write(&accounts, accounts_data).unwrap();
    fs::write(&formats, formats_data).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan07"])
        .arg(&accounts)
        .arg(&formats)
        .args(["10", "completos"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report_csv = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        report_csv,
        concat!(
            "code,name,type,format_code,format_name,balance_level,annex_type,reference_annex_type,requires_cost_center,requires_document_reference,requires_due_date,requires_area,reference_currency,requires_document_reference_2,bank_reconciliation,inflation_adjustment,requires_payment_method,tax_rate_type,registration_mode,debit_destination,credit_destination\n",
            "100,Caja,A,1,Activo,1,0,,false,false,false,false,MN,false,false,false,false,1,M,,\n",
            "200,Pasivo,P,2,Pasivo,3,P,V,false,true,true,true,US,true,true,true,true,2,A,601,701\n",
        )
    );
    fs::write(&report_data, report_csv).unwrap();

    let template = format!(
        "{}/reports/plan-cuentas-por-formato.typ",
        env!("CARGO_MANIFEST_DIR")
    );
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report_data.display()))
        .args(["--input", "table=10", "--input", "detail=completos"])
        .arg(template)
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    let text = Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let caja = text.find("Caja").unwrap();
    let pasivo = text.find("Pasivo").unwrap();
    assert!(caja < pasivo);
    assert!(text.contains("Nivel de saldo") && text.contains("Documento de referencia 2"));
    assert!(text.contains("Cuenta cargo") && text.contains("601"));
    assert!(text.contains("Cuenta abono") && text.contains("701"));
    assert!(text.contains("Paridad parcial"));
    assert_eq!(fs::read_to_string(&accounts).unwrap(), accounts_data);
    assert_eq!(fs::read_to_string(&formats).unwrap(), formats_data);
    fs::remove_dir_all(dir).unwrap();
}
