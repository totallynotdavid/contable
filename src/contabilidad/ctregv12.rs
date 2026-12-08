use crate::contabilidad::comprobantes;
use std::{error::Error, io::Write, path::Path};

#[derive(Clone, Copy)]
enum TipoCampo {
    Texto(usize),
    Fecha,
    Numero(usize),
}

#[derive(Clone, Copy)]
struct Campo {
    nombre: &'static str,
    tipo: TipoCampo,
}

const fn texto(nombre: &'static str, ancho: usize) -> Campo {
    Campo {
        nombre,
        tipo: TipoCampo::Texto(ancho),
    }
}

const fn fecha(nombre: &'static str) -> Campo {
    Campo {
        nombre,
        tipo: TipoCampo::Fecha,
    }
}

const fn numero(nombre: &'static str, decimales: usize) -> Campo {
    Campo {
        nombre,
        tipo: TipoCampo::Numero(decimales),
    }
}

const CAMPOS: [Campo; 57] = [
    texto("VT_SUBDIA", 2),
    texto("VT_COMPRO", 6),
    texto("VT_COLUM", 1),
    fecha("VT_FECCOM"),
    fecha("VT_FECDOC"),
    texto("VT_TIPDOC", 2),
    texto("VT_SERDOC", 4),
    texto("VT_NUMDOC", 20),
    texto("VT_CODMON", 2),
    numero("VT_TIPCAM", 4),
    numero("VT_MNIMPOR", 2),
    numero("VT_MNAFEC", 2),
    numero("VT_MNINAF", 2),
    numero("VT_MNIGV", 2),
    numero("VT_MNTOTAL", 2),
    numero("VT_MNISC", 2),
    numero("VT_MNOTR", 2),
    numero("VT_USIMPOR", 2),
    numero("VT_USAFEC", 2),
    numero("VT_USINAF", 2),
    numero("VT_USIGV", 2),
    numero("VT_USTOTAL", 2),
    numero("VT_USISC", 2),
    numero("VT_USOTR", 2),
    texto("VT_REFTD", 2),
    texto("VT_REFSER", 10),
    texto("VT_REFERE", 20),
    fecha("VT_REFFEC"),
    numero("VT_IGVPOR", 2),
    texto("VT_NOMBRE", 40),
    texto("VT_RUC", 18),
    fecha("VT_DATE"),
    texto("VT_HORA", 5),
    texto("VT_CUSER", 5),
    texto("VT_XTIPO", 1),
    fecha("VT_XFECHEM"),
    texto("VT_CODANE", 18),
    texto("VT_VANEXO", 1),
    texto("VT_GLOSA", 30),
    texto("VT_TIPDO2", 2),
    texto("VT_SERDO2", 4),
    texto("VT_NUMDO2", 20),
    texto("VT_TIPTAS", 3),
    numero("VT_MNBAIMR", 2),
    numero("VT_USBAIMR", 2),
    numero("VT_MNIGVR", 2),
    numero("VT_USIGVR", 2),
    numero("VT_MNEXPO", 2),
    numero("VT_USEXPO", 2),
    texto("VT_CSECUE", 7),
    texto("VT_REFMAQ", 20),
    texto("VT_KEYREG", 40),
    numero("VT_MDESCT", 2),
    numero("VT_UDESCT", 2),
    numero("VT_MNICBPER", 2),
    numero("VT_USICBPER", 2),
    fecha("VT_FECVEN"),
];

const TIPDOC: usize = 5;
const SERDOC: usize = 6;
const NUMDOC: usize = 7;

pub(crate) type Registro = Vec<String>;
pub(crate) type Registros = Vec<Registro>;
type Clave = (String, String, String);

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    escribir(&[], out)
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    escribir(&leer(path)?, out)
}

pub fn buscar(path: &Path, consulta: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let consulta = consulta.trim().to_lowercase();
    if consulta.is_empty() {
        return Err("search query must not be empty".into());
    }
    let filas: Registros = leer(path)?
        .into_iter()
        .filter(|fila| {
            fila.iter()
                .any(|campo| campo.to_lowercase().contains(&consulta))
        })
        .collect();
    escribir(&filas, out)
}

pub fn consultar(
    path: &Path,
    tipo_documento: &str,
    serie: &str,
    numero_documento: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let clave = clave_seleccion(tipo_documento, serie, numero_documento)?;
    let filas = leer(path)?;
    let fila = filas
        .iter()
        .find(|fila| clave_fila(fila) == clave)
        .ok_or("sales register row not found")?;
    escribir(std::slice::from_ref(fila), out)
}

pub fn modificar(
    path: &Path,
    tipo_documento: &str,
    serie: &str,
    numero_documento: &str,
    entrada: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let clave_anterior = clave_seleccion(tipo_documento, serie, numero_documento)?;
    let mut filas = leer(path)?;
    let fila_nueva = leer_entrada(entrada)?;
    let clave_nueva = clave_fila(&fila_nueva);
    let Some(indice) = filas
        .iter()
        .position(|fila| clave_fila(fila) == clave_anterior)
    else {
        return Err("sales register row not found".into());
    };
    if filas
        .iter()
        .enumerate()
        .any(|(i, fila)| i != indice && clave_fila(fila) == clave_nueva)
    {
        return Err("another sales register row already has the replacement document key".into());
    }
    filas[indice] = fila_nueva;
    escribir(&filas, out)
}

pub(crate) fn leer(path: &Path) -> Result<Registros, Box<dyn Error>> {
    let mut lector = csv::Reader::from_path(path)?;
    if lector
        .headers()?
        .iter()
        .ne(CAMPOS.iter().map(|campo| campo.nombre))
    {
        return Err(format!(
            "sales register columns must be {}",
            CAMPOS
                .iter()
                .map(|campo| campo.nombre)
                .collect::<Vec<_>>()
                .join(",")
        )
        .into());
    }
    let mut filas: Registros = Vec::new();
    for (indice, registro) in lector.records().enumerate() {
        let registro = registro?;
        let fila: Registro = registro.iter().map(str::to_owned).collect();
        validar_fila(&fila).map_err(|error| format!("row {}: {error}", indice + 2))?;
        if filas
            .iter()
            .any(|existente| clave_fila(existente) == clave_fila(&fila))
        {
            return Err(format!("row {}: duplicate document key", indice + 2).into());
        }
        filas.push(fila);
    }
    Ok(filas)
}

pub(crate) fn indice(nombre: &str) -> Option<usize> {
    CAMPOS.iter().position(|campo| campo.nombre == nombre)
}

pub(crate) fn blank_record() -> Registro {
    vec![String::new(); CAMPOS.len()]
}

fn leer_entrada(path: &Path) -> Result<Registro, Box<dyn Error>> {
    let filas = leer(path)?;
    if filas.len() != 1 {
        return Err("entry CSV must contain exactly one sales register row".into());
    }
    Ok(filas.into_iter().next().expect("one row was checked"))
}

pub(crate) fn validar_fila(fila: &[String]) -> Result<(), Box<dyn Error>> {
    if fila.len() != CAMPOS.len() {
        return Err(format!("sales register row must have {} fields", CAMPOS.len()).into());
    }
    for (campo, valor) in CAMPOS.iter().zip(fila) {
        match campo.tipo {
            TipoCampo::Texto(ancho) => {
                if valor.chars().count() > ancho {
                    return Err(format!("{} exceeds {ancho} characters", campo.nombre).into());
                }
            }
            TipoCampo::Fecha => {
                if !valor.is_empty() && !comprobantes::valid_date(valor) {
                    return Err(format!("{} must be blank or YYYY-MM-DD", campo.nombre).into());
                }
            }
            TipoCampo::Numero(decimales) => {
                if !valor.is_empty() && !decimal_valido(valor, decimales) {
                    return Err(format!(
                        "{} must be a decimal with at most {decimales} decimal places",
                        campo.nombre
                    )
                    .into());
                }
            }
        }
    }
    for indice in [TIPDOC, SERDOC, NUMDOC] {
        if fila[indice].trim().is_empty() {
            return Err(format!("{} is required", CAMPOS[indice].nombre).into());
        }
    }
    Ok(())
}

fn decimal_valido(valor: &str, decimales: usize) -> bool {
    let unsigned = valor.strip_prefix('-').unwrap_or(valor);
    let (entero, fraccion) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    !entero.is_empty()
        && entero.bytes().all(|byte| byte.is_ascii_digit())
        && !unsigned.ends_with('.')
        && fraccion.len() <= decimales
        && fraccion.bytes().all(|byte| byte.is_ascii_digit())
}

fn clave_seleccion(
    tipo_documento: &str,
    serie: &str,
    numero_documento: &str,
) -> Result<Clave, Box<dyn Error>> {
    for (campo, valor) in [
        ("document type", tipo_documento),
        ("document series", serie),
        ("document number", numero_documento),
    ] {
        if valor.trim().is_empty() {
            return Err(format!("{campo} is required").into());
        }
    }
    Ok((
        tipo_documento.to_owned(),
        serie.to_owned(),
        numero_documento.to_owned(),
    ))
}

fn clave_fila(fila: &[String]) -> Clave {
    (
        fila[TIPDOC].clone(),
        fila[SERDOC].clone(),
        fila[NUMDOC].clone(),
    )
}

pub(crate) fn escribir<W: Write>(filas: &[Registro], out: W) -> Result<(), Box<dyn Error>> {
    let mut escritor = csv::Writer::from_writer(out);
    escritor.write_record(CAMPOS.iter().map(|campo| campo.nombre))?;
    for fila in filas {
        escritor.write_record(fila)?;
    }
    escritor.flush()?;
    Ok(())
}
