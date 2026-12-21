use csv::Reader;
use std::{
    fs,
    io::Cursor,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn dbf(rows: &[(bool, [&str; 11])]) -> Vec<u8> {
    let fields = [
        ("AVANEXO", b'C', 1, 0),
        ("ACODANE", b'C', 18, 0),
        ("ADESANE", b'C', 40, 0),
        ("AREFANE", b'C', 50, 0),
        ("ARUC", b'C', 18, 0),
        ("ACODMON", b'C', 2, 0),
        ("AESTADO", b'C', 1, 0),
        ("ADATE", b'D', 8, 0),
        ("AHORA", b'C', 6, 0),
        ("AVRETE", b'C', 1, 0),
        ("APORRE", b'N', 7, 3),
    ];
    let header_len = 32 + fields.len() * 32 + 1;
    let record_len = 1 + fields.iter().map(|field| field.2 as usize).sum::<usize>();
    let mut result = vec![0; header_len];
    result[0..4].copy_from_slice(&[0x03, 126, 1, 1]);
    result[4..8].copy_from_slice(&(rows.len() as u32).to_le_bytes());
    result[8..10].copy_from_slice(&(header_len as u16).to_le_bytes());
    result[10..12].copy_from_slice(&(record_len as u16).to_le_bytes());
    for (index, (name, kind, width, decimals)) in fields.iter().enumerate() {
        let offset = 32 + index * 32;
        result[offset..offset + name.len()].copy_from_slice(name.as_bytes());
        result[offset + 11] = *kind;
        result[offset + 16] = *width;
        result[offset + 17] = *decimals;
    }
    result[header_len - 1] = 0x0d;

    for (deleted, values) in rows {
        result.push(if *deleted { b'*' } else { b' ' });
        for ((_, kind, width, _), value) in fields.iter().zip(values) {
            let encoded = encoding_rs::WINDOWS_1252.encode(value).0;
            assert!(encoded.len() <= *width as usize);
            if *kind == b'N' {
                result.extend(std::iter::repeat_n(b' ', *width as usize - encoded.len()));
                result.extend_from_slice(&encoded);
            } else {
                result.extend_from_slice(&encoded);
                result.extend(std::iter::repeat_n(b' ', *width as usize - encoded.len()));
            }
        }
    }
    result.push(0x1a);
    result
}

#[test]
fn ctanex07_loads_active_can_dbf_rows_through_the_legacy_cli_route() {
    let root = std::env::temp_dir().join(format!(
        "contable-ctanex07-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let source = root.join("CAN01.DBF");
    let current = root.join("current.csv");
    let types = root.join("annex-types.csv");
    let output_dir = root.join("loaded");
    let source_data = dbf(&[
        (
            false,
            [
                "P",
                "0001",
                "Source Name",
                "Source address",
                "20100000001",
                "MN",
                "V",
                "20261201",
                "12:30",
                "N",
                "0.000",
            ],
        ),
        (
            false,
            [
                "P",
                "0002",
                "Compañía Ágil",
                "Jr. Perú",
                "20100000002",
                "US",
                "V",
                "20261202",
                "13:40",
                "Y",
                "1.250",
            ],
        ),
        (
            true,
            [
                "P",
                "0003",
                "Deleted annex",
                "",
                "",
                "",
                "V",
                "20261203",
                "14:50",
                "N",
                "0.000",
            ],
        ),
    ]);
    let current_data = concat!(
        "type,code,name,reference,ruc,currency,status\n",
        "P,0001,Current Name,Current address,20100000001,MN,V\n"
    );
    let types_data = "code,name\nP,PROVEEDORES\n";
    fs::write(&source, &source_data).unwrap();
    fs::write(&current, current_data).unwrap();
    fs::write(&types, types_data).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "ctanex07",
            "cargar",
            source.to_str().unwrap(),
            current.to_str().unwrap(),
            types.to_str().unwrap(),
            output_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "annexes_added,already_present\n1,1\n"
    );
    assert_eq!(fs::read(&source).unwrap(), source_data);
    assert_eq!(fs::read_to_string(&current).unwrap(), current_data);
    assert_eq!(fs::read_to_string(&types).unwrap(), types_data);

    let output = fs::read(output_dir.join("ANEXOS.csv")).unwrap();
    let mut reader = Reader::from_reader(Cursor::new(output));
    let headers = reader.headers().unwrap().clone();
    let type_column = headers.iter().position(|header| header == "type").unwrap();
    let code_column = headers.iter().position(|header| header == "code").unwrap();
    let name_column = headers.iter().position(|header| header == "name").unwrap();
    let reference_column = headers
        .iter()
        .position(|header| header == "reference")
        .unwrap();
    let ruc_column = headers.iter().position(|header| header == "ruc").unwrap();
    let currency_column = headers
        .iter()
        .position(|header| header == "currency")
        .unwrap();
    let status_column = headers
        .iter()
        .position(|header| header == "status")
        .unwrap();
    let date_column = headers
        .iter()
        .position(|header| header == "legacy_adate")
        .unwrap();
    let time_column = headers
        .iter()
        .position(|header| header == "legacy_ahora")
        .unwrap();
    let retention_column = headers
        .iter()
        .position(|header| header == "legacy_avrete")
        .unwrap();
    let retention_rate_column = headers
        .iter()
        .position(|header| header == "legacy_aporre")
        .unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(type_column), Some("P"));
    assert_eq!(rows[0].get(code_column), Some("0001"));
    assert_eq!(&rows[0][name_column], "Current Name");
    assert_eq!(rows[1].get(type_column), Some("P"));
    assert_eq!(rows[1].get(code_column), Some("0002"));
    assert_eq!(&rows[1][name_column], "Compañía Ágil");
    assert_eq!(&rows[1][reference_column], "Jr. Perú");
    assert_eq!(&rows[1][ruc_column], "20100000002");
    assert_eq!(&rows[1][currency_column], "US");
    assert_eq!(&rows[1][status_column], "V");
    assert_eq!(&rows[1][date_column], "20261202");
    assert_eq!(&rows[1][time_column], "13:40");
    assert_eq!(&rows[1][retention_column], "Y");
    assert_eq!(&rows[1][retention_rate_column], "1.250");
}

#[test]
fn ctanex07_keeps_the_normalized_csv_route_and_its_previous_spelling() {
    let root = std::env::temp_dir().join(format!(
        "contable-ctanex07-csv-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let source = root.join("source.csv");
    let current = root.join("current.csv");
    let source_data = "type,code,name,reference,ruc,currency,status\nP,0002,Source Name,,,,V\n";
    let current_data = "type,code,name,reference,ruc,currency,status\nP,0001,Current Name,,,,V\n";
    fs::write(&source, source_data).unwrap();
    fs::write(&current, current_data).unwrap();

    for command in ["cargar-csv", "cargar"] {
        let output_dir = root.join(command);
        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args([
                "ctanex07",
                command,
                source.to_str().unwrap(),
                current.to_str().unwrap(),
                output_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            "annexes_added,already_present\n1,0\n"
        );
        let output = fs::read_to_string(output_dir.join("ANEXOS.csv")).unwrap();
        assert!(output.contains("P,0001,Current Name"));
        assert!(output.contains("P,0002,Source Name"));
    }
}
