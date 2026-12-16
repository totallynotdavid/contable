use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctbalc17-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

#[test]
fn emits_selected_detail_when_label_catalogs_are_unavailable() {
    let dir = temp_dir();
    let details = dir.join("CTCOMD.csv");
    fs::write(
        &details,
        concat!(
            "DSECUE,DSUBDIA,DCOMPRO,DCUENTA,DVANEXO,DCODANE,DCENCOS,DMEDPAG,DDH,",
            "DUSIMPOR,DMNIMPOR,DTIPDOC,DNUMDOC,DFECDOC2,DFECVEN2,DXGLOSA,DAREA,",
            "DVANEXO2,DCODANE2,DTIPDOR,DNUMDOR,DFECDO2,DTIPTAS,DIMPTAS,DIMPBUS,DIMPBMN\n",
            "0003,01,000001,4011,C,0001,0000001,001,D,12.50,45.75,01,INV-1,",
            "2025-02-01,2025-03-01,Retained detail,003,C,0002,01,REF-2,2025-02-01,",
            "1,18.00,12.50,45.75\n",
        ),
    )
    .unwrap();

    let output = cli(&[
        "ctbalc17",
        "detalle",
        details.to_str().unwrap(),
        "-",
        "-",
        "-",
        "01",
        "000001",
        "0003",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let row = reader.records().next().unwrap().unwrap();
    let field = |name: &str| {
        row.get(headers.iter().position(|header| header == name).unwrap())
            .unwrap()
    };

    assert_eq!(field("account"), "4011");
    assert_eq!(field("account_name"), "");
    assert_eq!(field("annex_name"), "");
    assert_eq!(field("cost_center_label"), "0000001");
    assert_eq!(field("payment_method_label"), "001");
    assert_eq!(field("area_label"), "003");
    assert_eq!(field("reference_annex_name"), "");
    assert_eq!(field("exchange_rate_type_name"), "");
    assert_eq!(field("us_amount"), "12.50");

    let missing_file = dir.join("missing-CTPLAN.csv");
    let missing_catalog = cli(&[
        "ctbalc17",
        "detalle",
        details.to_str().unwrap(),
        missing_file.to_str().unwrap(),
        "-",
        "-",
        "01",
        "000001",
        "0003",
    ]);
    assert!(!missing_catalog.status.success());
}
