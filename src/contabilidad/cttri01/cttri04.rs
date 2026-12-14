use super::parametros::{self, FixedValue, Projection, Slice};
use std::{error::Error, ffi::OsString, io::Write, path::Path};

const USAGE: &str =
    "contable cttri01 cttri04 listar TAB CTTABL.csv (TAB: 01-07) | parametros CTTABL.csv";

const fn fixed_value(
    name: &'static str,
    key: &'static str,
    start: usize,
    length: usize,
) -> FixedValue {
    FixedValue {
        section: "VARIABLES",
        name,
        table_code: "56",
        key,
        start,
        length,
        boolean: false,
    }
}

const FIXED_VALUES: &[FixedValue] = &[
    fixed_value("txtCCTAIGV", "IGV", 9, 12),
    fixed_value("txtCCTAIGVDes", "IGV", 23, 34),
    fixed_value("txtCCTAISC", "ISC", 9, 12),
    fixed_value("txtCCTAISCDes", "ISC", 23, 34),
    fixed_value("txtCCTAOTR", "OTR", 9, 12),
    fixed_value("txtCCTAOTRDes", "OTR", 23, 34),
    fixed_value("txtCCTADTO", "VDES", 9, 12),
    fixed_value("txtCCTADTODes", "VDES", 23, 34),
    fixed_value("txtCANEANU", "XANUL", 9, 18),
    fixed_value("txtCANEANUDes", "XANUL", 19, 35),
    fixed_value("txtCANEVAR", "XGEN", 0, 18),
    fixed_value("txtCANEVARDes", "XGEN", 19, 35),
    fixed_value("txtCLITGRA", "CLITGRA", 9, 12),
    fixed_value("txtCLITGRADES", "CLITGRA", 23, 34),
    fixed_value("txtIGVGRA", "IGVTGRA", 9, 12),
    fixed_value("txtIGVGRADEs", "IGVTGRA", 23, 34),
];

const VIEWS: &[(&str, Projection)] = &[
    (
        "01",
        Projection {
            table_code: "56",
            key_prefix: "CTA",
            exclude_key_prefix: None,
            fields: &[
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
            ],
        },
    ),
    (
        "02",
        Projection {
            table_code: "56",
            key_prefix: "DOC",
            exclude_key_prefix: None,
            fields: &[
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
                    name: "DATO05",
                    start: 58,
                    length: 1,
                },
            ],
        },
    ),
    (
        "03",
        Projection {
            table_code: "56",
            key_prefix: "SUB",
            exclude_key_prefix: None,
            fields: &[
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
                Slice {
                    name: "DATO06",
                    start: 9,
                    length: 2,
                },
            ],
        },
    ),
    (
        "04",
        Projection {
            table_code: "56",
            key_prefix: "VTA",
            exclude_key_prefix: None,
            fields: &[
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
                    start: 59,
                    length: 1,
                },
            ],
        },
    ),
    (
        "05",
        Projection {
            table_code: "56",
            key_prefix: "TIGV",
            exclude_key_prefix: None,
            fields: &[
                Slice {
                    name: "DATO01",
                    start: 0,
                    length: 3,
                },
                Slice {
                    name: "DATO02",
                    start: 9,
                    length: 5,
                },
            ],
        },
    ),
    (
        "06",
        Projection {
            table_code: "56",
            key_prefix: "ZIN",
            exclude_key_prefix: None,
            fields: &[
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
            ],
        },
    ),
    (
        "07",
        Projection {
            table_code: "56",
            key_prefix: "TISC",
            exclude_key_prefix: None,
            fields: &[
                Slice {
                    name: "DATO01",
                    start: 0,
                    length: 1,
                },
                Slice {
                    name: "DATO02",
                    start: 9,
                    length: 5,
                },
            ],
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
        Some("cttri04")
            if args.get(3).is_some_and(|value| value == "listar") && args.len() == 6 =>
        {
            let tab = tab.as_deref().unwrap_or_default();
            let view = VIEWS
                .iter()
                .find(|(id, _)| *id == tab)
                .map(|(_, view)| view)
                .ok_or_else(|| format!("CTTRI04 tab must be 01 through 07, got {tab:?}"))?;
            listar(view, Path::new(&args[5]), std::io::stdout().lock())
        }
        Some("cttri04")
            if args.get(3).is_some_and(|value| value == "parametros") && args.len() == 5 =>
        {
            parametros::listar_fijos(Path::new(&args[4]), FIXED_VALUES, std::io::stdout().lock())
        }
        _ => Err(USAGE.into()),
    }
}

fn listar(projection: &Projection, path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    parametros::listar(path, projection, out)
}
