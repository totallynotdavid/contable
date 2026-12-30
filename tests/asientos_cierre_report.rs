use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_WORKDIR: AtomicU64 = AtomicU64::new(0);

fn workdir() -> PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-asientos-cierre-report-{}-{}",
            std::process::id(),
            NEXT_WORKDIR.fetch_add(1, Ordering::Relaxed),
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create temporary directory {}: {error}", path.display()),
        }
    }
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn compile(data: &std::path::Path, pdf: &std::path::Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/tabla-cierre.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &std::path::Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn renders_closing_rules_and_rejects_invalid_operations() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let rules = dir.join("closing.csv");
    let data = dir.join("closing-list.csv");
    let pdf = dir.join("closing.pdf");
    fs::write(
        &rules,
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account\n",
            "001,01,Transferir ventas,001,T,70X,801101\n",
            "002,01,Saldar cuentas de clase 9,002,S,9X,\n",
            "003,01,Omitir cuenta de prueba,003,X,99X,\n",
        ),
    )
    .unwrap();
    let listed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "listar"])
        .arg(&rules)
        .output()
        .unwrap();
    assert!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    fs::write(&data, listed.stdout).unwrap();

    let rendered = compile(&data, &pdf);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    if available("pdftotext", &["-v"]) {
        let text = pdf_text(&pdf);
        for expected in [
            "Tabla de Cierre",
            "Transferir",
            "Saldar",
            "Omitir",
            "70X",
            "801101",
            "9X",
            "99X",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }

    fs::write(
        &data,
        concat!(
            "sequence,rule,description,voucher,operation,account,target_account,row\n",
            "001,01,Invalid operation,001,Z,70X,,1\n",
        ),
    )
    .unwrap();
    let invalid = compile(&data, &pdf);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Invalid closing operation"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_an_empty_closing_table() {
    if !available("typst", &["--version"]) {
        return;
    }
    let dir = workdir();
    let data = dir.join("closing-list.csv");
    let pdf = dir.join("closing.pdf");
    fs::write(
        &data,
        "sequence,rule,description,voucher,operation,account,target_account,row\n",
    )
    .unwrap();
    let rendered = compile(&data, &pdf);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&pdf).contains("No hay reglas de cierre configuradas"));
    }
    fs::remove_dir_all(dir).unwrap();
}
