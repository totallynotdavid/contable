use std::ffi::OsString;

pub const USAGE: &str = concat!(
    "contable ctmant02 exportar BUNDLE_DIR ACCOUNTS.csv ANNEXES.csv ",
    "EXCHANGE_RATES.csv GENERAL_TABLES.csv | ",
    "contable ctmant02 verificar BUNDLE_DIR | ",
    "contable ctmant02 cargar BUNDLE_DIR NEW_DATASET_DIR"
);

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctmant02")
        || !matches!(
            args.get(2).and_then(|operation| operation.to_str()),
            Some("exportar" | "verificar" | "cargar")
        )
    {
        return false;
    }

    args[1] = OsString::from("transferir-configuracion");
    true
}
