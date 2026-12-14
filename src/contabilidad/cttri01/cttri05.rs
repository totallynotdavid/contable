use super::parametros::{self, FixedValue, Projection, Slice};
use std::{error::Error, ffi::OsString, io::Write, path::Path};

const USAGE: &str =
    "contable cttri01 cttri05 listar TAB CTTABL.csv (TAB: 01-06, 09-12) | parametros CTTABL.csv";

const fn fixed_value(
    section: &'static str,
    name: &'static str,
    table_code: &'static str,
    key: &'static str,
    start: usize,
    length: usize,
    boolean: bool,
) -> FixedValue {
    FixedValue {
        section,
        name,
        table_code,
        key,
        start,
        length,
        boolean,
    }
}

const FIXED_VALUES: &[FixedValue] = &[
    fixed_value("VARIABLES", "txtCPROGEN", "53", "XGEN", 0, 18, false),
    fixed_value("VARIABLES", "txtCPROGENDes", "53", "XGEN", 19, 35, false),
    fixed_value("VARIABLES", "txtCCTAISC", "53", "ISC", 9, 12, false),
    fixed_value("VARIABLES", "txtCCTAISCDes", "53", "ISC", 23, 34, false),
    fixed_value("VARIABLES", "txtCCTAIGV", "53", "IGV", 9, 12, false),
    fixed_value("VARIABLES", "txtCCTAIGVDes", "53", "IGV", 23, 34, false),
    fixed_value("VARIABLES", "txtCTAIMPR", "53", "CTIR15", 9, 12, false),
    fixed_value("VARIABLES", "txtCTAIMPRDes", "53", "CTIR15", 23, 34, false),
    fixed_value("VARIABLES", "txtCTASIGV", "53", "TIGV", 0, 10, false),
    fixed_value("VARIABLES", "txtCCTAIGVx", "53", "ZZIGV", 9, 12, false),
    fixed_value("VARIABLES", "txtCCTAIGVxDes", "53", "ZZIGV", 23, 34, false),
    fixed_value("VARIABLES", "txtCANEREFx", "59", "ANEC", 0, 1, false),
    fixed_value("VARIABLES", "txtCANEREFxDes", "59", "ANEC", 14, 34, false),
    fixed_value("VARIABLES", "txtCCTAPERx", "P1", "CTAPCO", 0, 12, false),
    fixed_value("VARIABLES", "txtCCTAPERxDes", "P1", "CTAPCO", 19, 35, false),
    fixed_value("VARIABLES", "txtCCTAORD", "53", "DCTAIGV", 9, 12, false),
    fixed_value("VARIABLES", "txtCCTAORDDes", "53", "DCTAIGV", 19, 34, false),
    fixed_value("VARIABLES", "txtCCTAORH", "53", "HCTAIGV", 9, 12, false),
    fixed_value("VARIABLES", "txtCCTAORHDes", "53", "HCTAIGV", 23, 34, false),
    fixed_value("VARIABLES", "chkCCTAORD", "53", "ORDIGV", 0, 1, true),
    fixed_value("DETALLES", "txtCCTADET", "53", "DETCTA", 9, 12, false),
    fixed_value("DETALLES", "txtCCTADETDes", "53", "DETCTA", 23, 34, false),
    fixed_value("DETALLES", "txtCDOCDET", "53", "DETDOC", 0, 2, false),
    fixed_value("DETALLES", "txtCDOCDETDes", "53", "DETDOC", 19, 38, false),
    fixed_value("DETALLES", "txtCDEBHAB", "53", "DETDOC", 9, 1, false),
    fixed_value("DETALLES", "txtCMONUIT", "53", "DET4UIT", 0, 10, false),
];

const CTA: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 9,
        length: 12,
    },
    Slice {
        name: "DATO02",
        start: 23,
        length: 34,
    },
    Slice {
        name: "DATO03",
        start: 0,
        length: 2,
    },
    Slice {
        name: "DATO04",
        start: 2,
        length: 2,
    },
];

const DOC: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 0,
        length: 2,
    },
    Slice {
        name: "DATO02",
        start: 19,
        length: 38,
    },
    Slice {
        name: "DATO03",
        start: 9,
        length: 1,
    },
    Slice {
        name: "DATO04",
        start: 59,
        length: 1,
    },
];

const SUB: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 0,
        length: 4,
    },
    Slice {
        name: "DATO02",
        start: 19,
        length: 35,
    },
    Slice {
        name: "DATO03",
        start: 15,
        length: 1,
    },
    Slice {
        name: "DATO04",
        start: 14,
        length: 1,
    },
    Slice {
        name: "DATO05",
        start: 59,
        length: 1,
    },
];

const ACCOUNT_DESCRIPTION: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 9,
        length: 12,
    },
    Slice {
        name: "DATO02",
        start: 23,
        length: 34,
    },
];

const PURCHASE_SUB: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 0,
        length: 4,
    },
    Slice {
        name: "DATO02",
        start: 19,
        length: 35,
    },
];

const ACCOUNT_PREFIX: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 0,
        length: 12,
    },
    Slice {
        name: "DATO02",
        start: 14,
        length: 45,
    },
];

const DOCUMENT_ACCOUNT: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 0,
        length: 2,
    },
    Slice {
        name: "DATO02",
        start: 9,
        length: 45,
    },
];

const PURCHASE_DETAIL: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 0,
        length: 47,
    },
    Slice {
        name: "DATO02",
        start: 47,
        length: 7,
    },
    Slice {
        name: "DATO03",
        start: 55,
        length: 6,
    },
];

const DUA: &[Slice] = &[
    Slice {
        name: "DATO01",
        start: 0,
        length: 2,
    },
    Slice {
        name: "DATO02",
        start: 19,
        length: 38,
    },
    Slice {
        name: "DATO03",
        start: 9,
        length: 1,
    },
    Slice {
        name: "DATO04",
        start: 59,
        length: 1,
    },
];

const VIEWS: &[(&str, Projection)] = &[
    (
        "01",
        Projection {
            table_code: "53",
            key_prefix: "CTA",
            exclude_key_prefix: None,
            fields: CTA,
        },
    ),
    (
        "02",
        Projection {
            table_code: "53",
            key_prefix: "DOC",
            exclude_key_prefix: None,
            fields: DOC,
        },
    ),
    (
        "03",
        Projection {
            table_code: "53",
            key_prefix: "SUB",
            exclude_key_prefix: None,
            fields: SUB,
        },
    ),
    (
        "04",
        Projection {
            table_code: "53",
            key_prefix: "ZIN",
            exclude_key_prefix: None,
            fields: ACCOUNT_DESCRIPTION,
        },
    ),
    (
        "05",
        Projection {
            table_code: "53",
            key_prefix: "ZZOTR",
            exclude_key_prefix: None,
            fields: ACCOUNT_DESCRIPTION,
        },
    ),
    (
        "06",
        Projection {
            table_code: "53",
            key_prefix: "ZZSUB",
            exclude_key_prefix: None,
            fields: PURCHASE_SUB,
        },
    ),
    (
        "09",
        Projection {
            table_code: "59",
            key_prefix: "CTA",
            exclude_key_prefix: Some("CTAIGV"),
            fields: ACCOUNT_PREFIX,
        },
    ),
    (
        "10",
        Projection {
            table_code: "59",
            key_prefix: "DOC",
            exclude_key_prefix: None,
            fields: DOCUMENT_ACCOUNT,
        },
    ),
    (
        "11",
        Projection {
            table_code: "28",
            key_prefix: "",
            exclude_key_prefix: None,
            fields: PURCHASE_DETAIL,
        },
    ),
    (
        "12",
        Projection {
            table_code: "53",
            key_prefix: "DUA",
            exclude_key_prefix: None,
            fields: DUA,
        },
    ),
];

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let tab = args.get(4).map(|value| value.to_string_lossy());
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("cttri05")
            if args.get(3).is_some_and(|value| value == "parametros") && args.len() == 5 =>
        {
            parametros::listar_fijos(Path::new(&args[4]), FIXED_VALUES, std::io::stdout().lock())
        }
        Some("cttri05")
            if args.get(3).is_some_and(|value| value == "listar") && args.len() == 6 =>
        {
            let tab = tab.as_deref().unwrap_or_default();
            let view = VIEWS
                .iter()
                .find(|(id, _)| *id == tab)
                .map(|(_, view)| view)
                .ok_or_else(|| {
                    format!("CTTRI05 tab must be 01 through 06 or 09 through 12, got {tab:?}")
                })?;
            listar(view, Path::new(&args[5]), std::io::stdout().lock())
        }
        _ => Err(USAGE.into()),
    }
}

fn listar(projection: &Projection, path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    parametros::listar(path, projection, out)
}
