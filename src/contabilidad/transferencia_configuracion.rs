use crate::vouchers::column;
use csv::{Reader, Writer};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const RESOURCES: [&str; 4] = [
    "accounts.csv",
    "annexes.csv",
    "exchange-rates.csv",
    "general-tables.csv",
];
const MANIFEST_HEADERS: [&str; 3] = ["file", "bytes", "sha256"];

struct VerifiedBundle {
    files: Vec<(&'static str, Vec<u8>)>,
    manifest: Vec<u8>,
}

pub fn exportar(
    bundle: &Path,
    accounts: &Path,
    annexes: &Path,
    exchange_rates: &Path,
    general_tables: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let inputs = [accounts, annexes, exchange_rates, general_tables];
    let mut files = Vec::new();
    for (name, path) in RESOURCES.iter().zip(inputs) {
        let data = fs::read(path)?;
        validate_csv(name, &data)?;
        files.push((*name, data));
    }

    let parent = bundle
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err("bundle parent directory must already exist".into());
    }
    match fs::create_dir(bundle) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err("bundle directory already exists".into());
        }
        Err(error) => return Err(error.into()),
    }

    if let Err(error) = write_bundle(bundle, &files) {
        let _ = fs::remove_dir_all(bundle);
        return Err(error);
    }
    writeln!(out, "created configuration bundle {}", bundle.display())?;
    Ok(())
}

fn write_bundle(bundle: &Path, files: &[(&str, Vec<u8>)]) -> Result<(), Box<dyn Error>> {
    for (name, data) in files {
        fs::write(bundle.join(name), data)?;
    }

    let mut manifest = Writer::from_writer(Vec::new());
    manifest.write_record(MANIFEST_HEADERS)?;
    for (name, data) in files {
        let size = data.len().to_string();
        let digest = sha256(data);
        manifest.write_record([*name, &size, &digest])?;
    }
    manifest.flush()?;
    fs::write(bundle.join("manifest.csv"), manifest.into_inner()?)?;
    Ok(())
}

pub fn verificar(bundle: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    read_verified_bundle(bundle)?;
    writeln!(out, "verified four configuration CSV files")?;
    Ok(())
}

pub fn importar(
    bundle: &Path,
    destination: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let verified = read_verified_bundle(bundle)?;
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err("destination parent directory must already exist".into());
    }
    let name = destination
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or("destination must name a new directory")?;
    let bundle_root = bundle.canonicalize()?;
    let destination_root = parent.canonicalize()?.join(name);
    if destination_root.starts_with(&bundle_root) {
        return Err("destination directory must be outside the bundle".into());
    }

    match fs::create_dir(destination) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err("destination directory already exists".into());
        }
        Err(error) => return Err(error.into()),
    }

    let result = write_import(destination, &verified.files, &verified.manifest);
    if let Err(error) = result {
        let _ = fs::remove_dir_all(destination);
        return Err(error);
    }
    writeln!(
        out,
        "imported four configuration CSV files to {}",
        destination.display()
    )?;
    Ok(())
}

fn read_verified_bundle(bundle: &Path) -> Result<VerifiedBundle, Box<dyn Error>> {
    if !bundle.is_dir() {
        return Err(format!("bundle directory does not exist: {}", bundle.display()).into());
    }
    let manifest_path = bundle.join("manifest.csv");
    if !fs::symlink_metadata(&manifest_path)?.file_type().is_file() {
        return Err("bundle manifest must be a regular file".into());
    }
    let manifest_data = fs::read(manifest_path)?;
    let mut reader = Reader::from_reader(manifest_data.as_slice());
    if reader.headers()?.iter().ne(MANIFEST_HEADERS) {
        return Err("manifest columns must be file,bytes,sha256".into());
    }

    let mut entries = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != MANIFEST_HEADERS.len() {
            return Err(
                format!("manifest row {} has the wrong number of fields", index + 2).into(),
            );
        }
        let name = record[0].to_owned();
        let size = record[1].parse::<usize>()?;
        let digest = record[2].to_owned();
        if !RESOURCES.contains(&name.as_str()) {
            return Err(format!("manifest row {} names an unsupported file", index + 2).into());
        }
        if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(format!("manifest row {} has an invalid SHA-256 digest", index + 2).into());
        }
        if entries.insert(name.clone(), (size, digest)).is_some() {
            return Err(format!("manifest contains duplicate file {name}").into());
        }
    }
    if entries.len() != RESOURCES.len() {
        return Err("manifest must list all four configuration CSV files".into());
    }

    let mut files = Vec::with_capacity(RESOURCES.len());
    for name in RESOURCES {
        let (expected_size, expected_digest) = entries
            .get(name)
            .ok_or_else(|| format!("manifest is missing {name}"))?;
        let path = bundle.join(name);
        if !fs::symlink_metadata(&path)?.file_type().is_file() {
            return Err(format!("bundle file {name} must be a regular file").into());
        }
        let data = fs::read(path)?;
        validate_csv(name, &data)?;
        if data.len() != *expected_size || sha256(&data) != *expected_digest {
            return Err(format!("bundle file {name} does not match its manifest").into());
        }
        files.push((name, data));
    }
    Ok(VerifiedBundle {
        files,
        manifest: manifest_data,
    })
}

fn write_import(
    destination: &Path,
    files: &[(&str, Vec<u8>)],
    manifest: &[u8],
) -> Result<(), Box<dyn Error>> {
    for (name, data) in files {
        write_new_file(&destination.join(name), data)?;
    }
    write_new_file(&destination.join("manifest.csv"), manifest)?;
    Ok(())
}

fn write_new_file(path: &Path, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(data)?;
    file.flush()?;
    Ok(())
}

fn validate_csv(name: &str, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut reader = Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{name} has empty or duplicate columns").into());
    }
    let required: &[&str] = match name {
        "accounts.csv" => &["code", "name", "type"],
        "annexes.csv" => &[
            "type",
            "code",
            "name",
            "reference",
            "ruc",
            "currency",
            "status",
        ],
        "exchange-rates.csv" => &["date", "currency", "buy", "sell"],
        "general-tables.csv" => &["_deleted", "TCOD", "TCLAVE", "TDESCRI"],
        _ => return Err(format!("unsupported configuration file {name}").into()),
    };
    for field in required {
        column(&headers, field).map_err(|error| format!("{name}: {error}"))?;
    }
    if name == "exchange-rates.csv" && headers.len() != required.len() {
        return Err("exchange-rates.csv must have exactly date,currency,buy,sell columns".into());
    }
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!("{name} row {} has the wrong number of fields", index + 2).into());
        }
    }
    Ok(())
}

fn sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
