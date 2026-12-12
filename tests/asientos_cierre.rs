use std::{
    fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn write_char_dbf(path: &Path, fields: &[(&str, u8)], rows: &[(bool, &[&str])]) {
    let header_len = 32 + fields.len() * 32 + 1;
    let record_len = 1 + fields
        .iter()
        .map(|(_, width)| *width as usize)
        .sum::<usize>();
    let mut data = vec![0; header_len + record_len * rows.len()];
    data[0] = 0x03;
    data[4..8].copy_from_slice(&(rows.len() as u32).to_le_bytes());
    data[8..10].copy_from_slice(&(header_len as u16).to_le_bytes());
    data[10..12].copy_from_slice(&(record_len as u16).to_le_bytes());
    for (index, (name, width)) in fields.iter().enumerate() {
        let start = 32 + index * 32;
        data[start..start + name.len()].copy_from_slice(name.as_bytes());
        data[start + 11] = b'C';
        data[start + 16] = *width;
    }
    data[header_len - 1] = 0x0d;

    let mut offset = header_len;
    for (deleted, values) in rows {
        assert_eq!(values.len(), fields.len());
        data[offset] = if *deleted { b'*' } else { b' ' };
        offset += 1;
        for ((_, width), value) in fields.iter().zip(values.iter()) {
            assert!(value.len() <= *width as usize);
            data[offset..offset + *width as usize].fill(b' ');
            data[offset..offset + value.len()].copy_from_slice(value.as_bytes());
            offset += *width as usize;
        }
    }
    fs::write(path, data).unwrap();
}

#[test]
fn maintains_closing_rules_against_the_chart() {
    let dir = std::env::temp_dir().join(format!(
        "contable-cierre-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("closing.csv");
    let accounts = dir.join("accounts.csv");
    let original = "sequence,rule,description,voucher,operation,account,target_account\n";
    fs::write(&path, original).unwrap();
    fs::write(
        &accounts,
        "code,name,type\n701101,Venta principal,V\n701102,Venta secundaria,V\n801101,Resultado,P\n999999,Título,X\n",
    )
    .unwrap();

    let add = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["asientos-cierre", "agregar"])
            .arg(&path)
            .arg(&accounts)
            .args(args)
            .output()
            .unwrap()
    };
    let first = add(&["002", "01", "Omitir venta", "002", "X", "701102", "-"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    fs::write(&path, first.stdout).unwrap();

    let transfer = add(&["001", "01", "Cerrar ventas", "001", "T", "70X", "801101"]);
    assert!(
        transfer.status.success(),
        "{}",
        String::from_utf8_lossy(&transfer.stderr)
    );
    fs::write(&path, transfer.stdout).unwrap();
    let second_rule = add(&["001", "02", "Cerrar ventas", "001", "T", "701102", "801101"]);
    assert!(second_rule.status.success());
    fs::write(&path, &second_rule.stdout).unwrap();

    let modify_input = fs::read(&path).unwrap();
    let modified = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "modificar"])
        .arg(&path)
        .arg(&accounts)
        .args([
            "3",
            "002",
            "01",
            "Omitir venta ajustada",
            "002",
            "S",
            "701102",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    assert_eq!(fs::read(&path).unwrap(), modify_input);
    fs::write(&path, &modified.stdout).unwrap();

    let list_input = fs::read(&path).unwrap();
    let listed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "listar"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(listed.status.success());
    assert_eq!(fs::read(&path).unwrap(), list_input);
    let listed = String::from_utf8(listed.stdout).unwrap();
    assert!(listed.contains("001,01,Cerrar ventas,001,T,70X,801101,1"));
    assert!(listed.contains("001,02,Cerrar ventas,001,T,701102,801101,2"));
    assert!(listed.contains("002,01,Omitir venta ajustada,002,S,701102,,3"));

    let filtered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "listar"])
        .arg(&path)
        .arg("801101")
        .output()
        .unwrap();
    let filtered = String::from_utf8(filtered.stdout).unwrap();
    assert!(filtered.contains("001,01,Cerrar ventas,001,T,70X,801101,1"));
    assert!(filtered.contains("001,02,Cerrar ventas,001,T,701102,801101,2"));
    assert!(!filtered.contains("Omitir venta ajustada"));

    let emit_input = fs::read(&path).unwrap();
    let emitted = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "emitir"])
        .arg(&path)
        .arg("1")
        .output()
        .unwrap();
    assert!(
        emitted.status.success(),
        "{}",
        String::from_utf8_lossy(&emitted.stderr)
    );
    assert_eq!(fs::read(&path).unwrap(), emit_input);
    assert_eq!(
        String::from_utf8(emitted.stdout).unwrap(),
        "sequence,rule,description,voucher,operation,account,target_account\n001,01,Cerrar ventas,001,T,70X,801101\n001,02,Cerrar ventas,001,T,701102,801101\n"
    );
    let missing_sequence = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "emitir"])
        .arg(&path)
        .arg("013")
        .output()
        .unwrap();
    assert!(!missing_sequence.status.success());
    assert!(
        String::from_utf8_lossy(&missing_sequence.stderr)
            .contains("closing sequence 013 not found")
    );
    assert!(missing_sequence.stdout.is_empty());

    let invalid_target = add(&["003", "01", "Cuenta título", "003", "T", "701101", "999999"]);
    assert!(!invalid_target.status.success());
    assert!(String::from_utf8_lossy(&invalid_target.stderr).contains("title account"));
    assert!(invalid_target.stdout.is_empty());
    let unknown_pattern = add(&["003", "01", "Sin cuentas", "003", "S", "99X", "-"]);
    assert!(!unknown_pattern.status.success());
    assert!(String::from_utf8_lossy(&unknown_pattern.stderr).contains("no posting accounts"));
    let inconsistent = add(&["001", "03", "Otra glosa", "001", "T", "701101", "801101"]);
    assert!(!inconsistent.status.success());
    assert!(String::from_utf8_lossy(&inconsistent.stderr).contains("inconsistent description"));
    let mixed_operations = add(&["001", "03", "Cerrar ventas", "001", "S", "701101", "-"]);
    assert!(!mixed_operations.status.success());
    assert!(String::from_utf8_lossy(&mixed_operations.stderr).contains("inconsistent description"));
    let duplicate = add(&["001", "01", "Cerrar ventas", "001", "T", "701101", "801101"]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate closing rule"));

    let delete_input = fs::read(&path).unwrap();
    let delete = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "eliminar"])
        .arg(&path)
        .arg("1")
        .output()
        .unwrap();
    assert!(delete.status.success());
    assert_eq!(fs::read(&path).unwrap(), delete_input);
    assert_eq!(
        String::from_utf8(delete.stdout).unwrap(),
        "sequence,rule,description,voucher,operation,account,target_account\n001,02,Cerrar ventas,001,T,701102,801101\n002,01,Omitir venta ajustada,002,S,701102,\n"
    );
    let missing_row = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "eliminar"])
        .arg(&path)
        .arg("4")
        .output()
        .unwrap();
    assert!(!missing_row.status.success());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn imports_active_legacy_closing_rules() {
    let dir = std::env::temp_dir().join(format!(
        "contable-cierre-import-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let headers = dir.join("CCI01.DBF");
    let details = dir.join("CID01.dbf");
    let accounts = dir.join("accounts.csv");
    write_char_dbf(
        &headers,
        &[("CC_ASTO", 3), ("CC_DESCRI", 50), ("CC_COMPRO", 3)],
        &[
            (
                false,
                &["001", "PROVISION DISTRIBUCION DE LA RENTA NETA", "001"],
            ),
            (false, &["002", "Clear assets", "002"]),
            (false, &["003", "Omit income", "003"]),
            (true, &["004", "Deleted header", "004"]),
            (false, &["005", "No automatic rules", "005"]),
        ],
    );
    write_char_dbf(
        &details,
        &[
            ("CI_ASTO", 3),
            ("CI_SECU", 2),
            ("CI_FORMA", 1),
            ("CI_CUENTA", 8),
            ("CI_CTATRA", 8),
        ],
        &[
            (false, &["001", "01", "T", "70X", "801101"]),
            (false, &["001", "02", "T", "702X", "801101"]),
            (false, &["002", "01", "S", "101101", ""]),
            (false, &["003", "01", "X", "999X", ""]),
            (true, &["004", "01", "T", "70X", "801101"]),
        ],
    );
    fs::write(
        &accounts,
        "code,name,type\n701101,Sales,V\n702101,Other sales,V\n801101,Result,P\n101101,Cash,A\n",
    )
    .unwrap();
    let original_headers = fs::read(&headers).unwrap();
    let original_details = fs::read(&details).unwrap();

    let imported = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "importar", "cp1252"])
        .arg(&headers)
        .arg(&details)
        .arg(&accounts)
        .output()
        .unwrap();
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    assert_eq!(
        String::from_utf8(imported.stdout).unwrap(),
        "sequence,rule,description,voucher,operation,account,target_account\n001,01,PROVISION DISTRIBUCION DE LA RENTA NETA,001,T,70X,801101\n001,02,PROVISION DISTRIBUCION DE LA RENTA NETA,001,T,702X,801101\n002,01,Clear assets,002,S,101101,\n003,01,Omit income,003,X,999X,\n005,00,No automatic rules,005,,,\n"
    );
    assert_eq!(fs::read(&headers).unwrap(), original_headers);
    assert_eq!(fs::read(&details).unwrap(), original_details);

    let mut cp850_headers = original_headers.clone();
    let header_len = u16::from_le_bytes([cp850_headers[8], cp850_headers[9]]) as usize;
    let description = header_len + 1 + 3;
    cp850_headers[description + 7] = 0xe0;
    fs::write(&headers, &cp850_headers).unwrap();
    let imported_cp850 = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "importar", "cp850"])
        .arg(&headers)
        .arg(&details)
        .arg(&accounts)
        .output()
        .unwrap();
    assert!(
        imported_cp850.status.success(),
        "{}",
        String::from_utf8_lossy(&imported_cp850.stderr)
    );
    assert!(
        String::from_utf8(imported_cp850.stdout)
            .unwrap()
            .contains("PROVISIÓN DISTRIBUCION DE LA RENTA NETA")
    );
    fs::write(&headers, &original_headers).unwrap();

    write_char_dbf(
        &details,
        &[
            ("CI_ASTO", 3),
            ("CI_SECU", 2),
            ("CI_FORMA", 1),
            ("CI_CUENTA", 8),
            ("CI_CTATRA", 8),
        ],
        &[(false, &["004", "01", "T", "70X", "801101"])],
    );
    let orphan = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "importar", "cp1252"])
        .arg(&headers)
        .arg(&details)
        .arg(&accounts)
        .output()
        .unwrap();
    assert!(!orphan.status.success());
    assert!(String::from_utf8_lossy(&orphan.stderr).contains("unknown sequence 004"));
    assert!(orphan.stdout.is_empty());

    fs::remove_dir_all(dir).unwrap();
}
