use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    ctgnd: PathBuf,
    input: PathBuf,
    output: PathBuf,
    legacy_input: PathBuf,
    legacy_output: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctlibr82-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self {
            ctgnd: directory.join("CTGND.csv"),
            input: directory.join("PLE82.csv"),
            output: directory.join("output"),
            legacy_input: directory.join("PLE82-legacy.csv"),
            legacy_output: directory.join("legacy-output"),
            directory,
        };
        fs::create_dir(&fixture.output).unwrap();
        fs::create_dir(&fixture.legacy_output).unwrap();
        fixture.write_ctgnd();
        fixture
    }

    fn write_ctgnd(&self) {
        let initialized = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctrgnd01", "inicializar"])
            .output()
            .unwrap();
        assert_success(&initialized);
        let mut reader = csv::Reader::from_reader(initialized.stdout.as_slice());
        let headers = reader.headers().unwrap().clone();
        let mut row = vec![String::new(); headers.len()];
        for (field, value) in [
            ("ND_CPERIOD", "20250200"),
            ("ND_CPERIOP", "20250200"),
            ("ND_CSUBDIA", "03"),
            ("ND_CCOMPRO", "000123"),
            ("ND_TIPREG", "S"),
            ("ND_FECCOM", "2025-02-10"),
            ("ND_CODMON", "MN"),
            ("ND_CCODANE", "P0001"),
            ("ND_TIPDOC", "91"),
            ("ND_NUMDOC", "F001-15"),
            ("ND_FECDOC", "2025-02-08"),
            ("ND_CNUMIDP", "FOREIGN-01"),
            ("ND_CRAZSOP", "Proveedor Demo"),
            ("ND_CDIRECP", "1 Main Street"),
            ("ND_CNACIOP", "US01"),
            ("ND_CVINCUP", "01"),
            ("ND_CCONVEP", "01"),
            ("ND_CNUMIDB", "BENEF-01"),
            ("ND_CRAZSOB", "Beneficiario Demo"),
            ("ND_CNACIOB", "PE01"),
            ("ND_EXONERA", "1"),
            ("ND_TIPRENT", "01"),
            ("ND_MODSERV", "1"),
            ("ND_CTIPORG", "1"),
        ] {
            set(&headers, &mut row, field, value);
        }
        let mut other_period = row.clone();
        set(&headers, &mut other_period, "ND_CPERIOD", "20250100");
        set(&headers, &mut other_period, "ND_CCOMPRO", "000122");
        let mut writer = csv::Writer::from_path(&self.ctgnd).unwrap();
        writer.write_record(headers.iter()).unwrap();
        writer.write_record(row).unwrap();
        writer.write_record(other_period).unwrap();
        writer.flush().unwrap();
    }

    fn prepare(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctlibr82", "preparar-ctgnd"])
            .arg(&self.ctgnd)
            .arg("2025-02")
            .output()
            .unwrap()
    }

    fn emit(&self, input: &PathBuf, output: &PathBuf) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctlibr82", "emitir"])
            .arg(input)
            .args(["2025-02", "20123456789"])
            .arg(output)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn ctgnd_prefill_keeps_source_keys_and_emits_only_ple_fields() {
    let fixture = Fixture::new();
    let prepared = fixture.prepare();
    assert_success(&prepared);
    fs::write(&fixture.input, &prepared.stdout).unwrap();

    let mut reader = csv::Reader::from_path(&fixture.input).unwrap();
    let headers = reader.headers().unwrap().clone();
    let row = reader.records().next().unwrap().unwrap();
    assert!(reader.records().next().is_none());
    assert_eq!(value(&headers, &row, "source_nd_csubdia"), "03");
    assert_eq!(value(&headers, &row, "source_nd_ccompro"), "000123");
    assert_eq!(value(&headers, &row, "document_date"), "08/02/2025");
    assert_eq!(value(&headers, &row, "document_type"), "91");
    assert_eq!(value(&headers, &row, "provider_name"), "Proveedor Demo");
    assert_eq!(value(&headers, &row, "provider_identity"), "FOREIGN-01");
    assert_eq!(
        value(&headers, &row, "beneficiary_name"),
        "Beneficiario Demo"
    );
    assert_eq!(value(&headers, &row, "relationship_code"), "01");
    assert_eq!(value(&headers, &row, "period"), "20250200");
    assert_eq!(value(&headers, &row, "state"), "0");
    assert_eq!(value(&headers, &row, "cuo"), "");
    assert_eq!(value(&headers, &row, "total_amount"), "");
    assert_eq!(value(&headers, &row, "currency"), "");
    drop(reader);

    let mut reader = csv::Reader::from_path(&fixture.input).unwrap();
    let headers = reader.headers().unwrap().clone();
    let mut row = reader
        .records()
        .next()
        .unwrap()
        .unwrap()
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for (field, value) in [
        ("period", "20250200"),
        ("cuo", "CUO0001"),
        ("entry_number", "A000001"),
        ("document_series", "F001"),
        ("document_number", "15"),
        ("total_amount", "100.00"),
        ("currency", "PEN"),
        ("state", "0"),
    ] {
        set(&headers, &mut row, field, value);
    }
    let legacy_row = row.clone();
    let added_source_column = headers
        .iter()
        .position(|header| header == "source_nd_cnumuni")
        .unwrap();
    let legacy_headers = headers
        .iter()
        .enumerate()
        .filter_map(|(index, field)| (index != added_source_column).then_some(field))
        .collect::<Vec<_>>();
    let legacy_values = legacy_row
        .iter()
        .enumerate()
        .filter_map(|(index, value)| (index != added_source_column).then_some(value))
        .collect::<Vec<_>>();
    let mut writer = csv::Writer::from_path(&fixture.legacy_input).unwrap();
    writer.write_record(legacy_headers).unwrap();
    writer.write_record(legacy_values).unwrap();
    writer.flush().unwrap();

    let mut writer = csv::Writer::from_path(&fixture.input).unwrap();
    writer.write_record(headers.iter()).unwrap();
    writer.write_record(row).unwrap();
    writer.flush().unwrap();

    let emitted = fixture.emit(&fixture.input, &fixture.output);
    assert_success(&emitted);
    let paths = String::from_utf8(emitted.stdout).unwrap();
    let mut paths = paths.lines();
    let text_path = PathBuf::from(paths.next().unwrap());
    let review_path = PathBuf::from(paths.next().unwrap());
    assert!(paths.next().is_none());

    let text = fs::read_to_string(text_path).unwrap();
    assert!(text.ends_with("|\r\n"));
    assert_eq!(text.trim_end_matches("|\r\n").split('|').count(), 36);
    assert!(!text.contains("source_nd_csubdia"));

    let mut review = csv::Reader::from_path(review_path).unwrap();
    let review_headers = review.headers().unwrap().clone();
    let row = review.records().next().unwrap().unwrap();
    assert_eq!(value(&review_headers, &row, "source_nd_csubdia"), "03");
    assert_eq!(value(&review_headers, &row, "source_nd_numdoc"), "F001-15");
    assert!(value(&review_headers, &row, "legacy_parity").starts_with("partial:"));

    let legacy_emitted = fixture.emit(&fixture.legacy_input, &fixture.legacy_output);
    assert_success(&legacy_emitted);
}

fn set(headers: &csv::StringRecord, row: &mut [String], field: &str, value: &str) {
    let index = headers.iter().position(|header| header == field).unwrap();
    row[index] = value.to_owned();
}

fn value<'a>(headers: &csv::StringRecord, row: &'a csv::StringRecord, field: &str) -> &'a str {
    row.get(headers.iter().position(|header| header == field).unwrap())
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "status: {}\nstdout: {}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
