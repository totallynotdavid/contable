use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    sales_register: PathBuf,
    voucher_map: PathBuf,
    additions: PathBuf,
    output: PathBuf,
}

impl Fixture {
    fn new(identities: &[(&str, &str)]) -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctcpl514-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTCPL514 fixture directory: {error}"),
            }
        };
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

    fn write_sales_rows(&self, header_data: &[u8], identities: &[(&str, &str)]) {
        let mut reader = csv::Reader::from_reader(header_data);
        let headers = reader.headers().unwrap().clone();
        let mut writer = csv::WriterBuilder::new().has_headers(false).from_writer(
            fs::OpenOptions::new()
                .append(true)
                .open(&self.sales_register)
                .unwrap(),
        );
        for (index, (identity, currency)) in identities.iter().enumerate() {
            let number = index + 1;
            let mut row = vec![String::new(); headers.len()];
            set(&headers, &mut row, "VT_SUBDIA", "03");
            set(&headers, &mut row, "VT_COMPRO", &format!("{number:06}"));
            set(&headers, &mut row, "VT_FECCOM", "2025-03-10");
            set(&headers, &mut row, "VT_FECDOC", "2025-03-10");
            set(&headers, &mut row, "VT_TIPDOC", "01");
            set(&headers, &mut row, "VT_SERDOC", "B001");
            set(&headers, &mut row, "VT_NUMDOC", &format!("{number:06}"));
            set(&headers, &mut row, "VT_CODMON", currency);
            match *currency {
                "MN" => {
                    set(&headers, &mut row, "VT_MNAFEC", "100.00");
                    set(&headers, &mut row, "VT_MNIGV", "18.00");
                    set(&headers, &mut row, "VT_MNTOTAL", "118.00");
                }
                "US" => {
                    set(&headers, &mut row, "VT_TIPCAM", "3.75");
                    set(&headers, &mut row, "VT_USAFEC", "100.00");
                    set(&headers, &mut row, "VT_USEXPO", "10.00");
                    set(&headers, &mut row, "VT_USINAF", "5.00");
                    set(&headers, &mut row, "VT_UDESCT", "1.00");
                    set(&headers, &mut row, "VT_USIGV", "18.00");
                    set(&headers, &mut row, "VT_USISC", "2.00");
                    set(&headers, &mut row, "VT_USOTR", "3.00");
                    set(&headers, &mut row, "VT_USICBPER", "1.00");
                    set(&headers, &mut row, "VT_USTOTAL", "138.00");
                }
                _ => {}
            }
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
    let fixture = Fixture::new(&[("   12345678", "MN"), ("20123456789", "MN")]);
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
    let fixture = Fixture::new(&[("123456789", "MN")]);
    let output = fixture.generate();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("customer identity must be an 8-digit DNI or an 11-digit RUC"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn exports_us_archive_amounts_with_currency_and_exchange_rate() {
    let fixture = Fixture::new(&[("20123456789", "US"), ("20123456789", "MN")]);
    let output = fixture.generate();
    assert_success(&output);

    let text = fs::read_to_string(output_file(&output)).unwrap();
    let rows = text.lines().collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    let us = rows[0].split('|').collect::<Vec<_>>();
    assert_eq!(us[12], "10.00");
    assert_eq!(us[13], "100.00");
    assert_eq!(us[14], "-1.00");
    assert_eq!(us[15], "18.00");
    assert_eq!(us[18], "5.00");
    assert_eq!(us[19], "2.00");
    assert_eq!(us[22], "1.00");
    assert_eq!(us[23], "3.00");
    assert_eq!(us[24], "138.00");
    assert_eq!(us[25], "USD");
    assert_eq!(us[26], "3.750");
    let mn = rows[1].split('|').collect::<Vec<_>>();
    assert_eq!(mn[13], "100.00");
    assert_eq!(mn[24], "118.00");
    assert_eq!(mn[25], "PEN");
    assert_eq!(mn[26], "1.000");
}

#[test]
fn rejects_archive_currency_outside_mn_and_us() {
    let fixture = Fixture::new(&[("20123456789", "ZZ")]);
    let output = fixture.generate();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("uses unsupported currency ZZ"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
