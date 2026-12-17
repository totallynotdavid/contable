use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-diferencia-cambio-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn journal_for_ctregu04(source: &Path) -> PathBuf {
    let mut reader = csv::Reader::from_path(source).unwrap();
    let mut headers = reader.headers().unwrap().clone();
    let additional_headers = [
        "due_date",
        "document_reference_2_type",
        "document_reference_2_number",
        "document_reference_2_date",
        "memo",
    ]
    .into_iter()
    .filter(|name| !headers.iter().any(|header| header == *name))
    .collect::<Vec<_>>();
    for header in &additional_headers {
        headers.push_field(header);
    }
    let destination = source.parent().unwrap().join("journal-for-ctregu04.csv");
    let mut writer = csv::Writer::from_path(&destination).unwrap();
    writer.write_record(&headers).unwrap();
    for record in reader.records() {
        let mut row = record.unwrap();
        for _ in &additional_headers {
            row.push_field("");
        }
        writer.write_record(&row).unwrap();
    }
    writer.flush().unwrap();
    destination
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn compile_report(data: &Path, month: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input"])
        .arg(format!("month={month}"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/asientos-diferencia-cambio.typ"))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let extracted = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        extracted.status.success(),
        "{}",
        String::from_utf8_lossy(&extracted.stderr)
    );
    String::from_utf8(extracted.stdout).unwrap()
}

fn finalize(
    dir: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    annexes: &Path,
    document_types: &Path,
    voucher: &str,
) {
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(dir.join("periods.csv"))
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .args(["00", voucher, "-"])
        .arg(annexes)
        .arg(document_types)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(states, output.stdout).unwrap();
}

#[test]
fn imports_table_55_and_lists_consolidated_balances_to_regularize() {
    let dir = temp_dir();
    let legacy = dir.join("legacy.csv");
    let parameters = dir.join("parameters.csv");
    fs::write(
        &legacy,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI\n",
            "false,55,CTA01,\"120101      Receivable account\"\n",
            "false,55,CTA02,\"120102      Annex receivable account\"\n",
            "false,55,CTA03,\"120301      Document receivable account\"\n",
            "false,55,SUB,\"55 Regularization subjournal\"\n",
            "false,55,XGA,\"776101      Exchange gain\"\n",
            "false,55,XGP,\"676101      Exchange loss\"\n",
            "true,55,CTA04,\"120401      Deleted account\"\n",
            "false,06,FT,\"Invoice type\"\n",
        ),
    )
    .unwrap();
    let imported = cli(&[
        "asientos-diferencia-cambio",
        "importar",
        legacy.to_str().unwrap(),
    ]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    fs::write(&parameters, &imported.stdout).unwrap();
    let parameters_text = String::from_utf8(imported.stdout).unwrap();
    assert!(parameters_text.contains("CTA01,120101,Receivable account"));
    assert!(parameters_text.contains("CTA02,120102,Annex receivable account"));
    assert!(parameters_text.contains("CTA03,120301,Document receivable account"));
    assert!(parameters_text.contains("SUB,55,Regularization subjournal"));
    assert!(!parameters_text.contains("CTA04"));

    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let annexes = dir.join("annexes.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-03-02,00,000001,P,\n",
            "2024-03-03,00,000002,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_currency,requires_document_reference\n",
            "120101,Receivables,A,1,,MN,N\n",
            "120102,Annex receivables,A,2,C,US,N\n",
            "120301,Document receivables,A,3,C,US,S\n",
            "201,Offset,P,1,,MN,N\n",
            "676101,Exchange loss,G,1,,MN,N\n",
            "776101,Exchange gain,G,1,,MN,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,A1,Customer One,,20100000001,MN,V\n",
            "C,A2,Customer Two,,20100000002,US,V\n",
            "C,A3,Customer Three,,20100000003,MN,V\n",
        ),
    )
    .unwrap();
    fs::write(&document_types, "table,code,name,side\n06,FA,Invoice,\n").unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date\n",
            "2024-03-02,00,000001,MN,120101,D,100.00,,,,\n",
            "2024-03-02,00,000001,MN,201,H,100.00,,,,\n",
            "2024-03-02,00,000001,US,120101,D,10.00,,,,\n",
            "2024-03-02,00,000001,US,201,H,10.00,,,,\n",
            "2024-03-02,00,000001,MN,120102,D,50.00,A1,,,\n",
            "2024-03-02,00,000001,MN,201,H,50.00,,,,\n",
            "2024-03-02,00,000001,US,120102,D,5.00,A1,,,\n",
            "2024-03-02,00,000001,US,201,H,5.00,,,,\n",
            "2024-03-02,00,000001,MN,120102,D,30.00,A2,,,\n",
            "2024-03-02,00,000001,MN,201,H,30.00,,,,\n",
            "2024-03-02,00,000001,US,120102,D,3.00,A2,,,\n",
            "2024-03-02,00,000001,US,201,H,3.00,,,,\n",
            "2024-03-02,00,000001,MN,120102,H,5.00,A3,,,\n",
            "2024-03-02,00,000001,MN,201,D,5.00,,,,\n",
            "2024-03-02,00,000001,MN,120301,D,20.00,A1,FA,INV-1,2024-03-02\n",
            "2024-03-02,00,000001,MN,201,H,20.00,,,,\n",
            "2024-03-02,00,000001,US,120301,D,2.00,A1,FA,INV-1,2024-03-02\n",
            "2024-03-02,00,000001,US,201,H,2.00,,,,\n",
            "2024-03-02,00,000001,MN,120301,D,30.00,A1,FA,INV-2,2024-03-02\n",
            "2024-03-02,00,000001,MN,201,H,30.00,,,,\n",
            "2024-03-02,00,000001,US,120301,D,3.00,A1,FA,INV-2,2024-03-02\n",
            "2024-03-02,00,000001,US,201,H,3.00,,,,\n",
            "2024-03-03,00,000002,MN,120101,H,100.00,,,,\n",
            "2024-03-03,00,000002,MN,201,D,100.00,,,,\n",
            "2024-03-03,00,000002,US,120102,H,5.00,A1,,,\n",
            "2024-03-03,00,000002,US,201,D,5.00,,,,\n",
            "2024-03-03,00,000002,US,120102,H,3.00,A2,,,\n",
            "2024-03-03,00,000002,US,201,D,3.00,,,,\n",
            "2024-03-03,00,000002,US,120301,H,2.00,A1,FA,INV-1,2024-03-02\n",
            "2024-03-03,00,000002,US,201,D,2.00,,,,\n",
            "2024-03-03,00,000002,US,120301,H,3.00,A1,FA,INV-2,2024-03-02\n",
            "2024-03-03,00,000002,US,201,D,3.00,,,,\n",
        ),
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n").unwrap();

    for voucher in ["000001", "000002"] {
        finalize(
            &dir,
            &states,
            &journal,
            &accounts,
            &annexes,
            &document_types,
            voucher,
        );
    }
    let preview = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "previo"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg("2024-03")
        .arg("-")
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    fs::write(&periods, preview.stdout).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-diferencia-cambio", "generar-diferencia"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg(&parameters)
        .arg("2024-03")
        .arg("--references")
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let candidates = String::from_utf8(output.stdout).unwrap();
    assert!(candidates.starts_with(
        "subjournal,account,account_name,balance_level,annex_type,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,original_currency,original_balance,other_currency,other_balance\n"
    ));
    assert!(candidates.contains("55,120101,Receivables,1,,,,,,,,,,,MN,0.00,US,10.00"));
    assert!(candidates.contains("55,120102,Annex receivables,2,C,A1,,,,,,,,,US,0.00,MN,50.00"));
    assert!(candidates.contains("55,120102,Annex receivables,2,C,A2,,,,,,,,,US,0.00,MN,30.00"));
    assert!(candidates.contains(
        "55,120301,Document receivables,3,C,A1,,FA,INV-1,2024-03-02,,,,,US,0.00,MN,20.00"
    ));
    assert!(candidates.contains(
        "55,120301,Document receivables,3,C,A1,,FA,INV-2,2024-03-02,,,,,US,0.00,MN,30.00"
    ));
    assert!(candidates.contains("55,120102,Annex receivables,2,C,A3,,,,,,,,,US,0.00,MN,-5.00"));
    assert_eq!(candidates.lines().count(), 7);

    let candidate_file = dir.join("difference-change-posting-candidates.csv");
    let posting_candidates = candidates.replace(
        "55,120102,Annex receivables,2,C,A3,,,,,,,,,US,0.00,MN,-5.00",
        "55,120102,Annex receivables,2,C,A3,,FA,INV-A3,2024-03-03,2024-03-31,NA,SECOND-1,2024-03-04,US,0.00,MN,-5.00",
    );
    fs::write(&candidate_file, posting_candidates).unwrap();
    let posting_journal = journal_for_ctregu04(&journal);
    let output_directory = dir.join("difference-change-vouchers");
    let generated = cli(&[
        "ctregu04",
        "generar-asientos",
        candidate_file.to_str().unwrap(),
        posting_journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        parameters.to_str().unwrap(),
        "2024-03-31",
        output_directory.to_str().unwrap(),
    ]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let manifest = String::from_utf8(generated.stdout).unwrap();
    assert!(manifest.contains("US,030001,"));
    assert!(manifest.contains("MN,030002,"));

    let read_voucher = |path: &Path| {
        let mut reader = csv::Reader::from_path(path).unwrap();
        let headers = reader.headers().unwrap().clone();
        let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
        (headers, rows)
    };
    let (us_headers, us_rows) = read_voucher(&output_directory.join("030001-us.csv"));
    let us_field = |name: &str| us_headers.iter().position(|header| header == name).unwrap();
    assert_eq!(us_rows.len(), 2);
    assert!(us_rows.iter().any(|row| {
        row.get(us_field("account")) == Some("120101")
            && row.get(us_field("side")) == Some("H")
            && row.get(us_field("us_amount")) == Some("10.00")
    }));
    assert!(us_rows.iter().any(|row| {
        row.get(us_field("account")) == Some("676101")
            && row.get(us_field("side")) == Some("D")
            && row.get(us_field("us_amount")) == Some("10.00")
    }));

    let (mn_headers, mn_rows) = read_voucher(&output_directory.join("030002-mn.csv"));
    let mn_field = |name: &str| mn_headers.iter().position(|header| header == name).unwrap();
    assert_eq!(mn_rows.len(), 7);
    assert!(mn_rows.iter().any(|row| {
        row.get(mn_field("account")) == Some("120102")
            && row.get(mn_field("annex")) == Some("A3")
            && row.get(mn_field("side")) == Some("D")
            && row.get(mn_field("mn_amount")) == Some("5.00")
            && row.get(mn_field("document_reference_2_type")) == Some("NA")
            && row.get(mn_field("document_reference_2_number")) == Some("SECOND-1")
            && row.get(mn_field("document_reference_2_date")) == Some("2024-03-04")
    }));
    assert!(mn_rows.iter().any(|row| {
        row.get(mn_field("account")) == Some("776101")
            && row.get(mn_field("side")) == Some("H")
            && row.get(mn_field("mn_amount")) == Some("5.00")
    }));

    let mut candidate_lines = candidates.lines();
    let one_currency_file = dir.join("difference-change-us-only.csv");
    fs::write(
        &one_currency_file,
        format!(
            "{}\n{}\n",
            candidate_lines.next().unwrap(),
            candidate_lines.next().unwrap()
        ),
    )
    .unwrap();
    let one_currency_directory = dir.join("difference-change-us-only");
    let single_currency = cli(&[
        "ctregu04",
        "generar-asientos",
        one_currency_file.to_str().unwrap(),
        posting_journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        parameters.to_str().unwrap(),
        "2024-03-31",
        one_currency_directory.to_str().unwrap(),
    ]);
    assert!(
        single_currency.status.success(),
        "{}",
        String::from_utf8_lossy(&single_currency.stderr)
    );
    assert!(one_currency_directory.join("030001-us.csv").exists());
    assert!(!one_currency_directory.join("030002-mn.csv").exists());

    if available("typst", &["--version"]) {
        let candidate_file = dir.join("difference-change-candidates.csv");
        let pdf = dir.join("difference-change-candidates.pdf");
        fs::write(&candidate_file, candidates.as_bytes()).unwrap();
        let rendered = compile_report(&candidate_file, "2024-03", &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );

        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&pdf);
            for expected in [
                "Regularización de diferencia de cambio",
                "2024-03",
                "120101",
                "Receivables",
                "Saldo de referencia",
                "MN 0.00",
                "US 10.00",
                "INV-2",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }

        let header_only = dir.join("difference-change-empty.csv");
        let header = candidates.lines().next().unwrap();
        fs::write(&header_only, header).unwrap();
        let empty_pdf = dir.join("difference-change-empty.pdf");
        let empty_render = compile_report(&header_only, "2024-03", &empty_pdf);
        assert!(
            empty_render.status.success(),
            "{}",
            String::from_utf8_lossy(&empty_render.stderr)
        );
        if available("pdftotext", &["-v"]) {
            assert!(pdf_text(&empty_pdf).contains("No hay saldos pendientes"));
        }
    }
}

#[test]
fn requires_the_month_to_be_consolidated_before_generating_candidates() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let parameters = dir.join("parameters.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(
        &accounts,
        "code,name,type,balance_level,annex_type,reference_currency\n",
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n").unwrap();
    fs::write(
        &parameters,
        concat!(
            "key,value,description\n",
            "CTA01,120101,Receivables\n",
            "SUB,55,Regularization subjournal\n",
            "XGA,776101,Exchange gain\n",
            "XGP,676101,Exchange loss\n",
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-diferencia-cambio", "generar-diferencia"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg(&parameters)
        .arg("2024-03")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("has not been consolidated"));
    assert!(output.stdout.is_empty());
}
