use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctanex06-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTANEX06 fixture directory: {error}"),
        }
    }
}

fn cli(
    annexes: &Path,
    types: &Path,
    selected_type: &str,
    order: &str,
    spacing: &str,
    page_by_type: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctanex06")
        .arg(annexes)
        .arg(types)
        .args([selected_type, order, spacing, page_by_type])
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn render(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctanex06.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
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
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn ctanex06_filters_orders_and_renders_annexes_through_the_cli_route() {
    let dir = temp_dir();
    let annexes = dir.join("annexes.csv");
    let types = dir.join("annex-types.csv");
    let report_csv = dir.join("annex-report.csv");
    let report_pdf = dir.join("annex-report.pdf");
    let annexes_data = concat!(
        "type,code,name,reference,ruc,currency,status\n",
        "C,C002,Zeta Cliente,Referencia Z,20100000002,MN,V\n",
        "P,P002,Gamma Proveedor,Referencia G,20200000002,US,A\n",
        "C,C001,Alpha Cliente,Referencia A,20100000001,US,V\n",
        "P,P001,Beta Proveedor,Referencia B,20200000001,MN,V\n",
    );
    let types_data = "code,name\nC,CLIENTES\nP,PROVEEDORES\n";
    fs::write(&annexes, annexes_data).unwrap();
    fs::write(&types, types_data).unwrap();

    let all_by_name = cli(&annexes, &types, "-", "nombre", "1", "S");
    assert_success(&all_by_name);
    assert_eq!(fs::read_to_string(&annexes).unwrap(), annexes_data);
    assert_eq!(fs::read_to_string(&types).unwrap(), types_data);
    let all_by_name_csv = String::from_utf8(all_by_name.stdout).unwrap();
    assert_eq!(
        all_by_name_csv,
        concat!(
            "record_type,parity,selected_type,sort_order,spacing,page_by_type,type,type_name,code,name,reference,ruc,currency,status\n",
            "criteria,partial,-,nombre,1,S,,,,,,,,\n",
            "detail,partial,-,nombre,1,S,C,CLIENTES,C001,Alpha Cliente,Referencia A,20100000001,US,V\n",
            "detail,partial,-,nombre,1,S,C,CLIENTES,C002,Zeta Cliente,Referencia Z,20100000002,MN,V\n",
            "detail,partial,-,nombre,1,S,P,PROVEEDORES,P001,Beta Proveedor,Referencia B,20200000001,MN,V\n",
            "detail,partial,-,nombre,1,S,P,PROVEEDORES,P002,Gamma Proveedor,Referencia G,20200000002,US,A\n",
        )
    );
    fs::write(&report_csv, &all_by_name_csv).unwrap();

    let compiled = render(&report_csv, &report_pdf);
    assert_success(&compiled);
    let text = pdf_text(&report_pdf);
    for expected in [
        "Trabajo parcial.",
        "Tipo C · CLIENTES",
        "Tipo P · PROVEEDORES",
        "Alpha Cliente",
        "Zeta Cliente",
        "Beta Proveedor",
        "Gamma Proveedor",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    assert!(text.find("Alpha Cliente").unwrap() < text.find("Zeta Cliente").unwrap());
    assert!(text.find("Zeta Cliente").unwrap() < text.find("Tipo P · PROVEEDORES").unwrap());

    let selected_type = cli(&annexes, &types, "P", "codigo", "2", "N");
    assert_success(&selected_type);
    assert_eq!(fs::read_to_string(&annexes).unwrap(), annexes_data);
    assert_eq!(
        String::from_utf8(selected_type.stdout).unwrap(),
        concat!(
            "record_type,parity,selected_type,sort_order,spacing,page_by_type,type,type_name,code,name,reference,ruc,currency,status\n",
            "criteria,partial,P,codigo,2,N,,,,,,,,\n",
            "detail,partial,P,codigo,2,N,P,PROVEEDORES,P001,Beta Proveedor,Referencia B,20200000001,MN,V\n",
            "detail,partial,P,codigo,2,N,P,PROVEEDORES,P002,Gamma Proveedor,Referencia G,20200000002,US,A\n",
        )
    );

    let invalid_spacing = cli(&annexes, &types, "-", "codigo", "3", "N");
    assert!(!invalid_spacing.status.success());
    assert!(invalid_spacing.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&invalid_spacing.stderr)
            .contains("annex report spacing must be 1 or 2 lines")
    );
    assert_eq!(fs::read_to_string(&annexes).unwrap(), annexes_data);
    fs::remove_dir_all(dir).unwrap();
}
