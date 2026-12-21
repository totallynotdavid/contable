use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-ctmovi03-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", path.display()),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn csv_value(data: &[u8], key_name: &str, key: &str, value_name: &str) -> String {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers().unwrap().clone();
    let key_column = headers.iter().position(|name| name == key_name).unwrap();
    let value_column = headers.iter().position(|name| name == value_name).unwrap();
    reader
        .records()
        .map(Result::unwrap)
        .find(|row| &row[key_column] == key)
        .unwrap()[value_column]
        .to_owned()
}

#[test]
fn converts_detail_rates_through_ctmovi03() {
    let directory = temp_dir();
    let rates = directory.join("rates.csv");
    let voucher = directory.join("voucher.csv");
    fs::write(
        &rates,
        "date,currency,buy,sell\n2025-01-15,US,3.7000000,3.8000000\n",
    )
    .unwrap();
    fs::write(
        &voucher,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,conversion_type,rate_date,rate_selection,exchange_rate\n",
            "2025-01-15,01,000004,101,D,100.00,,M,,,\n",
            "2025-01-15,01,000004,201,H,100.00,,M,,,\n",
        ),
    )
    .unwrap();
    let original_rates = fs::read(&rates).unwrap();
    let original_voucher = fs::read(&voucher).unwrap();

    let converted = cli(&[
        "ctmovi03",
        "convertir-detalle",
        "MN",
        rates.to_str().unwrap(),
        voucher.to_str().unwrap(),
    ]);
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert_eq!(
        csv_value(&converted.stdout, "account", "101", "us_amount"),
        "27.03"
    );
    assert_eq!(
        csv_value(&converted.stdout, "account", "201", "us_amount"),
        "27.03"
    );
    assert_eq!(fs::read(&rates).unwrap(), original_rates);
    assert_eq!(fs::read(&voucher).unwrap(), original_voucher);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn registers_manually_entered_bimonetary_lines_through_ctmovi03() {
    let directory = temp_dir();
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let voucher = directory.join("voucher.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    let journal_output = directory.join("journal-new.csv");
    let states_output = directory.join("states-new.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(
        &voucher,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount\n",
            "2025-01-02,01,000001,101,D,100.00,25.00\n",
            "2025-01-02,01,000001,201,H,100.00,25.00\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    let original_voucher = fs::read(&voucher).unwrap();

    let registered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi03", "registrar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&voucher)
        .arg(&accounts)
        .arg(&journal_output)
        .arg(&states_output)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    assert_eq!(
        fs::read_to_string(&journal_output).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,000001,MN,101,D,100.00\n",
            "2025-01-02,01,000001,US,101,D,25.00\n",
            "2025-01-02,01,000001,MN,201,H,100.00\n",
            "2025-01-02,01,000001,US,201,H,25.00\n",
        )
    );
    assert_eq!(fs::read(&voucher).unwrap(), original_voucher);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn filters_and_exports_sql_attachment_rows_through_ctmovi03() {
    let directory = temp_dir();
    let ctccomc = directory.join("CTCOMC.csv");
    let cttabl = directory.join("CTTABL.csv");
    let cpcarx = directory.join("CPCARX.csv");
    let utfrec = directory.join("UTFREC.csv");
    let selected = directory.join("selected.csv");

    fs::write(
        &ctccomc,
        concat!(
            "CSUBDIA,CCOMPRO,CFECCOM2,CCODMON,CTOTAL,CGLOSA,CFLAG,CSITUA,CORIG\n",
            "01,000001,2025-01-15,MN,100.00,Invoice,0,F,CC\n",
            "01,000002,2025-01-20,MN,200.00,Pending,0,P,CC\n",
            "01,000003,2025-02-15,US,300.00,Other month,0,F,CC\n",
        ),
    )
    .unwrap();
    let table_06_description = format!("{}01", "x".repeat(58));
    fs::write(
        &cttabl,
        format!("TCOD,TCLAVE,TDESCRI\n53,SUB1,01  General\n06,01,{table_06_description}\n"),
    )
    .unwrap();
    fs::write(
        &cpcarx,
        concat!(
            "CP_CSUBDIA,CP_CCOMPRO,CP_CVANEXO,CP_CCODIGO,CP_CTIPDOC,CP_CNUMDOC\n",
            "01,000001,C,00001,01,F001-123\n",
            "01,000002,C,00002,01,F002-123\n",
            "01,000003,C,00003,02,F003-999\n",
        ),
    )
    .unwrap();
    fs::write(
        &utfrec,
        concat!(
            "UV_CSUBDIA,UV_CCOMPRO,UV_CIMATDO,UV_CIMANDO,UV_BARCHIVO_HEX\n",
            "01,000001,XML,001,3c783e\n",
            "01,000001,PDF,001,25504446\n",
            "01,000002,XML,001,3c703e\n",
            "01,000003,XML,001,3c6f3e\n",
        ),
    )
    .unwrap();
    let original_ctccomc = fs::read(&ctccomc).unwrap();
    let original_cttabl = fs::read(&cttabl).unwrap();
    let original_cpcarx = fs::read(&cpcarx).unwrap();
    let original_utfrec = fs::read(&utfrec).unwrap();

    let result = cli(&[
        "ctmovi03",
        "consulta-sql",
        ctccomc.to_str().unwrap(),
        cttabl.to_str().unwrap(),
        cpcarx.to_str().unwrap(),
        utfrec.to_str().unwrap(),
        "2025",
        "01",
        "finalizado",
        "01",
        "123",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let subjournal_column = headers.iter().position(|name| name == "CSUBDIA").unwrap();
    let voucher_column = headers.iter().position(|name| name == "CCOMPRO").unwrap();
    let xml_column = headers
        .iter()
        .position(|name| name == "CP_BXML_HEX")
        .unwrap();
    let pdf_column = headers
        .iter()
        .position(|name| name == "CP_BPDF_HEX")
        .unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0][subjournal_column], "01");
    assert_eq!(&rows[0][voucher_column], "000001");
    assert_eq!(&rows[0][xml_column], "0x3C783E");
    assert_eq!(&rows[0][pdf_column], "0x25504446");

    let mut source = csv::Reader::from_reader(result.stdout.as_slice());
    let headers = source.headers().unwrap().clone();
    let select_column = headers.iter().position(|name| name == "Seleccion").unwrap();
    let mut selected_writer = csv::Writer::from_writer(Vec::new());
    selected_writer.write_record(headers.iter()).unwrap();
    for record in source.records() {
        let record = record.unwrap();
        let values = record
            .iter()
            .enumerate()
            .map(|(index, value)| {
                if index == select_column {
                    "True".to_owned()
                } else {
                    value.to_owned()
                }
            })
            .collect::<Vec<_>>();
        selected_writer.write_record(values).unwrap();
    }
    fs::write(&selected, selected_writer.into_inner().unwrap()).unwrap();

    let xml_directory = directory.join("xml-export");
    let xml = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi03", "exportar-adjuntos", "XML"])
        .arg(&selected)
        .arg(&cttabl)
        .arg(&xml_directory)
        .output()
        .unwrap();
    assert!(
        xml.status.success(),
        "{}",
        String::from_utf8_lossy(&xml.stderr)
    );
    assert_eq!(
        fs::read(xml_directory.join("00001-01-F001-123.XML")).unwrap(),
        b"<x>"
    );

    let pdf_directory = directory.join("pdf-export");
    let pdf = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi03", "exportar-adjuntos", "PDF"])
        .arg(&selected)
        .arg(&cttabl)
        .arg(&pdf_directory)
        .output()
        .unwrap();
    assert!(
        pdf.status.success(),
        "{}",
        String::from_utf8_lossy(&pdf.stderr)
    );
    assert_eq!(
        fs::read(pdf_directory.join("00001-01-F001-123.PDF")).unwrap(),
        b"%PDF"
    );
    assert!(selected.is_file());
    assert_eq!(fs::read(&ctccomc).unwrap(), original_ctccomc);
    assert_eq!(fs::read(&cttabl).unwrap(), original_cttabl);
    assert_eq!(fs::read(&cpcarx).unwrap(), original_cpcarx);
    assert_eq!(fs::read(&utfrec).unwrap(), original_utfrec);

    fs::remove_dir_all(directory).unwrap();
}
