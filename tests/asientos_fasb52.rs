use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-fasb52-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed),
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
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ajuste-fasb52.typ"))
        .arg(pdf)
        .output()
        .unwrap()
}

fn with_closing_rate(bytes: &[u8], replacement: &str) -> Vec<u8> {
    let mut reader = csv::Reader::from_reader(bytes);
    let headers = reader.headers().unwrap().clone();
    let rate = headers
        .iter()
        .position(|header| header == "closing_rate")
        .unwrap();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers).unwrap();
    for record in reader.records() {
        let mut fields = record
            .unwrap()
            .iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        fields[rate] = replacement.to_owned();
        writer.write_record(fields).unwrap();
    }
    writer.into_inner().unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let extracted = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(extracted.status.success());
    String::from_utf8(extracted.stdout).unwrap()
}

fn finalize(
    dir: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    annexes: &Path,
    document_types: &Path,
) {
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(dir.join("periods.csv"))
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .args(["00", "000001", "-"])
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
fn imports_table_58_and_calculates_month_end_adjustment_candidates() {
    let dir = temp_dir();
    let legacy = dir.join("legacy.csv");
    let parameters = dir.join("parameters.csv");
    fs::write(
        &legacy,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI\n",
            "false,58,CTA01,\"120101   M        Monetary account\"\n",
            "false,58,CTA02,\"120102   V        Dollar account\"\n",
            "false,58,CTA03,\"120103   M        Small balance account\"\n",
            "false,58,CTA04,\"104001   M        Bank account\"\n",
            "false,58,SUB,\"56 FASB52 adjustments\"\n",
            "false,58,XGA,\"776101   M        Exchange gain\"\n",
            "false,58,XGP,\"676101   V        Exchange loss\"\n",
            "false,58,XMON,UZ\n",
            "true,58,CTA05,\"120105   M        Deleted account\"\n",
            "false,55,CTA06,\"120106   M        Other table\"\n",
        ),
    )
    .unwrap();
    let imported = cli(&["asientos-fasb52", "importar", legacy.to_str().unwrap()]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    fs::write(&parameters, &imported.stdout).unwrap();
    let parameters_text = String::from_utf8(imported.stdout).unwrap();
    assert!(parameters_text.contains("CTA01,120101,M,Monetary account"));
    assert!(parameters_text.contains("CTA02,120102,V,Dollar account"));
    assert!(parameters_text.contains("CTA04,104001,M,Bank account"));
    assert!(parameters_text.contains("SUB,56,,FASB52 adjustments"));
    assert!(parameters_text.contains("XMON,UZ,,"));
    assert!(!parameters_text.contains("CTA05"));
    assert!(!parameters_text.contains("CTA06"));

    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let annexes = dir.join("annexes.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&periods, "month,status\n2024-03,P\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-15,00,000001,P,\n",
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_currency,requires_document_reference\n",
            "120101,Monetary account,A,1,,MN,N\n",
            "120102,Dollar account,A,2,C,US,N\n",
            "120103,Small balance account,A,3,C,MN,S\n",
            "104001,Bank account,A,2,0,,N\n",
            "201001,Offset account,P,1,,MN,N\n",
            "676101,Exchange loss,G,1,,MN,N\n",
            "776101,Exchange gain,G,1,,MN,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date\n",
            "2024-03-15,00,000001,MN,120101,D,100.00,,,,\n",
            "2024-03-15,00,000001,MN,201001,H,100.00,,,,\n",
            "2024-03-15,00,000001,US,120101,D,20.00,,,,\n",
            "2024-03-15,00,000001,US,201001,H,20.00,,,,\n",
            "2024-03-15,00,000001,US,120102,D,10.00,A2,,,\n",
            "2024-03-15,00,000001,US,201001,H,10.00,,,,\n",
            "2024-03-15,00,000001,MN,120102,D,35.00,A2,,,\n",
            "2024-03-15,00,000001,MN,201001,H,35.00,,,,\n",
            "2024-03-15,00,000001,MN,120103,D,0.10,A1,FA,INV-1,2024-03-15\n",
            "2024-03-15,00,000001,MN,201001,H,0.10,,,,\n",
            "2024-03-15,00,000001,MN,104001,D,40.00,BANK1,,,\n",
            "2024-03-15,00,000001,MN,201001,H,40.00,,,,\n",
            "2024-03-15,00,000001,US,104001,D,9.00,BANK1,,,\n",
            "2024-03-15,00,000001,US,201001,H,9.00,,,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &rates,
        "date,currency,buy,sell\n2024-03-01,US,3.7000000,3.8000000\n2024-03-31,UZ,4.0000000,3.8000000\n",
    )
    .unwrap();
    fs::write(
        &annexes,
        "type,code,name,reference,ruc,currency,status\nC,A1,Customer One,,20100000001,MN,V\nC,A2,Customer Two,,20100000002,US,V\n0,BANK1,Bank One,,,MN,V\n",
    )
    .unwrap();
    fs::write(&document_types, "table,code,name,side\n06,FA,Invoice,\n").unwrap();
    finalize(
        &dir,
        &states,
        &journal,
        &accounts,
        &annexes,
        &document_types,
    );

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-fasb52", "calcular"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg(&parameters)
        .arg("2024-03")
        .args(["--references"])
        .arg(&annexes)
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let rate_type = headers
        .iter()
        .position(|header| header == "rate_type")
        .unwrap();
    let current = headers
        .iter()
        .position(|header| header == "current_balance")
        .unwrap();
    let target = headers
        .iter()
        .position(|header| header == "target_balance")
        .unwrap();
    let adjustment = headers
        .iter()
        .position(|header| header == "adjustment")
        .unwrap();
    let annex = headers.iter().position(|header| header == "annex").unwrap();
    let document_number = headers
        .iter()
        .position(|header| header == "document_number")
        .unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 4);
    let monetary = rows.iter().find(|row| &row[account] == "120101").unwrap();
    assert_eq!(&monetary[rate_type], "M");
    assert_eq!(&monetary[current], "20.00");
    assert_eq!(&monetary[target], "25.00");
    assert_eq!(&monetary[adjustment], "5.00");

    let dollar = rows.iter().find(|row| &row[account] == "120102").unwrap();
    assert_eq!(&dollar[rate_type], "V");
    assert_eq!(&dollar[current], "35.00");
    assert_eq!(&dollar[target], "38.00");
    assert_eq!(&dollar[adjustment], "3.00");
    assert_eq!(&dollar[annex], "A2");

    let bank = rows.iter().find(|row| &row[account] == "104001").unwrap();
    assert_eq!(&bank[current], "9.00");
    assert_eq!(&bank[target], "10.00");
    assert_eq!(&bank[adjustment], "1.00");
    assert_eq!(&bank[annex], "BANK1");

    let rounding = rows.iter().find(|row| &row[account] == "120103").unwrap();
    assert_eq!(&rounding[target], "0.03");
    assert_eq!(&rounding[adjustment], "0.03");
    assert_eq!(&rounding[annex], "A1");
    assert_eq!(&rounding[document_number], "INV-1");

    if available("typst", &["--version"]) {
        let candidates = dir.join("fasb52-candidates.csv");
        let pdf = dir.join("fasb52-candidates.pdf");
        fs::write(&candidates, &output.stdout).unwrap();
        let rendered = compile_report(&candidates, "2024-03", &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&pdf);
            for expected in [
                "Ajuste Diferencia de Cambio FASB52",
                "2024-03",
                "120101",
                "25.00",
                "120102",
                "38.00",
                "104001",
                "10.00",
                "INV-1",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }

            let header_only = dir.join("fasb52-empty.csv");
            let header = output.stdout.split(|byte| *byte == b'\n').next().unwrap();
            fs::write(&header_only, header).unwrap();
            let empty_pdf = dir.join("fasb52-empty.pdf");
            let empty_render = compile_report(&header_only, "2024-03", &empty_pdf);
            assert!(
                empty_render.status.success(),
                "{}",
                String::from_utf8_lossy(&empty_render.stderr)
            );
            assert!(pdf_text(&empty_pdf).contains("No hay ajustes que revisar"));
        }

        let invalid_candidates = dir.join("fasb52-zero-rate.csv");
        fs::write(
            &invalid_candidates,
            with_closing_rate(&output.stdout, "0.0000"),
        )
        .unwrap();
        let invalid_pdf = dir.join("fasb52-zero-rate.pdf");
        let invalid_render = compile_report(&invalid_candidates, "2024-03", &invalid_pdf);
        assert!(
            !invalid_render.status.success(),
            "Typst accepted zero closing rates"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn requires_month_consolidation_and_a_month_end_uz_rate() {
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
    fs::write(
        &rates,
        "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n2024-03-30,UZ,4.00,4.00\n",
    )
    .unwrap();
    fs::write(
        &parameters,
        concat!(
            "key,value,rate_type,description\n",
            "CTA01,120101,M,Monetary account\n",
            "SUB,56,,FASB52 adjustments\n",
            "XGA,776101,M,Exchange gain\n",
            "XGP,676101,V,Exchange loss\n",
            "XMON,UZ,,\n",
        ),
    )
    .unwrap();
    let output = cli(&[
        "asientos-fasb52",
        "calcular",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        parameters.to_str().unwrap(),
        "2024-03",
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("has not been consolidated"));
    assert!(output.stdout.is_empty());

    fs::write(&periods, "month,status\n2024-03,P\n").unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_currency\n",
            "120101,Monetary account,A,1,,MN\n",
            "676101,Exchange loss,G,1,,MN\n",
            "776101,Exchange gain,G,1,,MN\n",
        ),
    )
    .unwrap();
    fs::write(
        &parameters,
        concat!(
            "key,value,rate_type,description\n",
            "CTA01,120101,M,Monetary account\n",
            "SUB,56,,FASB52 adjustments\n",
            "XGA,776101,M,Exchange gain\n",
            "XGP,676101,V,Exchange loss\n",
            "XMON,UZ,,\n",
        ),
    )
    .unwrap();
    let output = cli(&[
        "asientos-fasb52",
        "calcular",
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        rates.to_str().unwrap(),
        parameters.to_str().unwrap(),
        "2024-03",
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("last day of the month"));
    assert!(output.stdout.is_empty());
    fs::remove_dir_all(dir).unwrap();
}
