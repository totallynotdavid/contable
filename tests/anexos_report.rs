use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "contable-anexos-report-{}-{}-{sequence}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!("{}/reports/anexos.typ", env!("CARGO_MANIFEST_DIR")))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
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
fn renders_annex_rows_in_input_order_and_ignores_listing_columns() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }
    if !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: pdftotext is not installed");
        return;
    }

    let dir = workdir();
    let data = dir.join("annexes.csv");
    let pdf = dir.join("annexes.pdf");
    fs::write(
        &data,
        concat!(
            "type,code,name,reference,ruc,currency,status,legacy_ahora,row\n",
            "P,EXT0001,Proveedor extranjero,Referencia EXT,EXT-001,US,V,03:57,2\n",
            "C,20100000001,Cliente de prueba,Av. Ejemplo 123,20100000001,MN,A,03:58,1\n",
        ),
    )
    .unwrap();
    let result = compile(&data, &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "Reporte de anexos",
        "Tipo",
        "Código",
        "Nombre",
        "Referencia",
        "RUC",
        "Moneda",
        "Estado",
        "EXT0001",
        "Proveedor extranjero",
        "US",
        "20100000001",
        "Cliente de prueba",
        "MN",
        "A",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    assert!(!text.contains("legacy_ahora"));
    assert!(!text.contains("03:57"));
    assert!(!text.contains("03:58"));
    assert!(text.find("EXT0001").unwrap() < text.find("20100000001").unwrap());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_header_only_csv_with_an_empty_message() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }
    let dir = workdir();
    let data = dir.join("annexes.csv");
    let pdf = dir.join("annexes.pdf");
    fs::write(
        &data,
        "type,code,name,reference,ruc,currency,status,row,legacy_ahora\n",
    )
    .unwrap();
    let result = compile(&data, &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&pdf).contains("No hay anexos para mostrar."));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_malformed_annex_csv() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }
    let dir = workdir();
    let data = dir.join("annexes.csv");
    let pdf = dir.join("annexes.pdf");
    for (name, csv, expected) in [
        (
            "missing required header",
            "type,code,name,reference,ruc,currency\nC,001,Cliente,,123,MN\n",
            "Expected one CSV column named status",
        ),
        (
            "wrong row width",
            "type,code,name,reference,ruc,currency,status\nC,001,Cliente,,123,MN,V,extra\n",
            "failed to parse CSV",
        ),
        (
            "invalid currency",
            "type,code,name,reference,ruc,currency,status\nC,001,Cliente,,123,EUR,V\n",
            "Invalid annex currency EUR",
        ),
        (
            "invalid status",
            "type,code,name,reference,ruc,currency,status\nC,001,Cliente,,123,MN,X\n",
            "Invalid annex status X",
        ),
        (
            "unsupported extra column",
            "type,code,name,reference,ruc,currency,status,notes\nC,001,Cliente,,123,MN,V,ignored\n",
            "Unexpected annex CSV column notes",
        ),
    ] {
        fs::write(&data, csv).unwrap();
        let result = compile(&data, &pdf);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(expected),
            "case {name}: expected {expected:?} in stderr {stderr}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
