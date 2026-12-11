use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    sales_register: PathBuf,
    voucher_map: PathBuf,
    additions: PathBuf,
    output: PathBuf,
}

impl Fixture {
    fn new(identities: &[&str]) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctcpl514-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self {
            sales_register: directory.join("sales-register.csv"),
            voucher_map: directory.join("voucher-map.csv"),
            additions: directory.join("sales-additions.csv"),
            output: directory.join("output"),
            directory,
        };
        fs::create_dir(&fixture.output).unwrap();

        let initial = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctregv12", "crear"])
            .output()
            .unwrap();
        assert_success(&initial);
        fs::write(&fixture.sales_register, &initial.stdout).unwrap();
        fixture.write_sales_rows(&initial.stdout, identities);

        let mut map = csv::Writer::from_path(&fixture.voucher_map).unwrap();
        map.write_record([
            "subjournal",
            "voucher",
            "cuo",
            "entry_number",
            "sales_reference",
            "purchase_reference",
            "consignment_reference",
        ])
        .unwrap();
        for (index, _) in identities.iter().enumerate() {
            let number = index + 1;
            map.write_record([
                "03".to_owned(),
                format!("{number:06}"),
                format!("CUO{number}"),
                format!("A{number:06}"),
                String::new(),
                String::new(),
                String::new(),
            ])
            .unwrap();
        }
        map.flush().unwrap();

        let initial = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcpl510", "crear"])
            .output()
            .unwrap();
        assert_success(&initial);
        fs::write(&fixture.additions, initial.stdout).unwrap();
        fixture
    }

    fn write_sales_rows(&self, header_data: &[u8], identities: &[&str]) {
        let mut reader = csv::Reader::from_reader(header_data);
        let headers = reader.headers().unwrap().clone();
        let mut writer = csv::WriterBuilder::new().has_headers(false).from_writer(
            fs::OpenOptions::new()
                .append(true)
                .open(&self.sales_register)
                .unwrap(),
        );
        for (index, identity) in identities.iter().enumerate() {
            let number = index + 1;
            let mut row = vec![String::new(); headers.len()];
            set(&headers, &mut row, "VT_SUBDIA", "03");
            set(&headers, &mut row, "VT_COMPRO", &format!("{number:06}"));
            set(&headers, &mut row, "VT_FECCOM", "2025-03-10");
            set(&headers, &mut row, "VT_FECDOC", "2025-03-10");
            set(&headers, &mut row, "VT_TIPDOC", "01");
            set(&headers, &mut row, "VT_SERDOC", "B001");
            set(&headers, &mut row, "VT_NUMDOC", &format!("{number:06}"));
            set(&headers, &mut row, "VT_CODMON", "MN");
            set(&headers, &mut row, "VT_MNAFEC", "100.00");
            set(&headers, &mut row, "VT_MNIGV", "18.00");
            set(&headers, &mut row, "VT_MNTOTAL", "118.00");
            set(&headers, &mut row, "VT_NOMBRE", "Cliente de prueba");
            set(&headers, &mut row, "VT_RUC", identity);
            writer.write_record(row).unwrap();
        }
        writer.flush().unwrap();
    }

    fn generate(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcpl514"])
            .arg(&self.sales_register)
            .arg(&self.voucher_map)
            .arg(&self.additions)
            .args(["2025-03", "20123456789"])
            .arg(&self.output)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn set(headers: &csv::StringRecord, row: &mut [String], name: &str, value: &str) {
    let index = headers.iter().position(|header| header == name).unwrap();
    row[index] = value.to_owned();
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn output_file(output: &Output) -> PathBuf {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let path = stdout
        .lines()
        .next()
        .expect("CTCPL514 prints the PLE output path");
    assert!(Path::new(path).is_file());
    PathBuf::from(path)
}

#[test]
fn emits_dni_and_ruc_identity_types_and_unpads_dni() {
    let fixture = Fixture::new(&["   12345678", "20123456789"]);
    let output = fixture.generate();
    assert_success(&output);

    let text = fs::read_to_string(output_file(&output)).unwrap();
    let rows = text.lines().collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    let dni = rows[0].split('|').collect::<Vec<_>>();
    assert_eq!(dni[9], "1");
    assert_eq!(dni[10], "12345678");
    let ruc = rows[1].split('|').collect::<Vec<_>>();
    assert_eq!(ruc[9], "6");
    assert_eq!(ruc[10], "20123456789");
}

#[test]
fn rejects_customer_identity_without_a_supported_digit_length() {
    let fixture = Fixture::new(&["123456789"]);
    let output = fixture.generate();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("customer identity must be an 8-digit DNI or an 11-digit RUC"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
