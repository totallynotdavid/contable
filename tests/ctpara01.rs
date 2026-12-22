use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctpara01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPARA01 fixture directory: {error}"),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn ctpara01_lists_supported_settings_and_updates_only_confirmed_keys() {
    let directory = temp_dir();
    let source = directory.join("CTG.csv");
    let configured = directory.join("configured.csv");
    let currency_configured = directory.join("currency.csv");
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,EXTRA\n",
        "false,93,PUDETRA,N,purchase\n",
        "false,93,PUDISCOS,S,cost\n",
        "false,93,PUWSSUNA,S,web\n",
        "false,93,PUMONPRE,MN,budget\n",
        "false,93,UNRELATED,keep,other\n",
        "true,93,PUGVENIE,S,deleted\n",
        "false,00,93,Table 93 name,header\n",
    );
    fs::write(&source, original).unwrap();

    assert_eq!(
        success(cli(&["ctpara01", "listar", source.to_str().unwrap()])),
        concat!(
            "key,value\n",
            "PUWSSUNA,S\n",
            "PUMONPRE,MN\n",
            "PUDISCOS,S\n",
            "PUDETRA,N\n",
        )
    );

    let updated = success(cli(&[
        "ctpara01",
        "configurar",
        source.to_str().unwrap(),
        "PUDETRA",
        "S",
    ]));
    fs::write(&configured, updated).unwrap();
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    let configured_text = fs::read_to_string(&configured).unwrap();
    assert!(configured_text.contains("false,93,PUDETRA,S,purchase\n"));
    assert!(configured_text.contains("false,93,UNRELATED,keep,other\n"));
    assert!(configured_text.contains("false,00,93,Table 93 name,header\n"));

    let changed_currency = success(cli(&[
        "ctpara01",
        "configurar",
        configured.to_str().unwrap(),
        "PUMONPRE",
        "US",
    ]));
    fs::write(&currency_configured, changed_currency).unwrap();
    let listed = success(cli(&[
        "ctpara01",
        "listar",
        currency_configured.to_str().unwrap(),
    ]));
    assert_eq!(
        listed,
        concat!(
            "key,value\n",
            "PUWSSUNA,S\n",
            "PUMONPRE,US\n",
            "PUDISCOS,S\n",
            "PUDETRA,S\n",
        )
    );
}

#[test]
fn ctpara01_rejects_unmapped_and_invalid_settings_without_output() {
    let directory = temp_dir();
    let source = directory.join("CTG.csv");
    let original = "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,93,PUDISCOS,S\n";
    fs::write(&source, original).unwrap();

    for (key, value, expected) in [
        ("COS", "S", "has no recovered Table 93 key"),
        ("PUDETRA", "Y", "switch value must be S or N"),
        ("PUMONPRE", "LOCAL", "PUMONPRE value must be MN or US"),
    ] {
        let output = cli(&[
            "ctpara01",
            "configurar",
            source.to_str().unwrap(),
            key,
            value,
        ]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
        assert!(output.stdout.is_empty());
        assert_eq!(fs::read_to_string(&source).unwrap(), original);
    }
}
