use std::{env, error::Error, io::Write, time::Duration};

use reqwest::{Url, blocking::Client};
use serde::{Deserialize, Serialize};
use time::{Date, format_description};

const DEFAULT_API_BASE: &str = "https://api.sunat.gob.pe/v1/contribuyente/contribuyentes";
const DEFAULT_TOKEN_BASE: &str = "https://api-seguridad.sunat.gob.pe/v1/clientesextranet";
const SUNAT_SCOPE: &str = "https://api.sunat.gob.pe/v1/contribuyente/contribuyentes";
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize)]
struct CpeRequest<'a> {
    #[serde(rename = "numRuc")]
    num_ruc: &'a str,
    #[serde(rename = "codComp")]
    cod_comp: &'a str,
    #[serde(rename = "numeroSerie")]
    numero_serie: &'a str,
    numero: &'a str,
    #[serde(rename = "fechaEmision")]
    fecha_emision: &'a str,
    monto: &'a str,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct QueryResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    message: String,
    #[serde(default, rename = "errorCode")]
    error_code: String,
    #[serde(default)]
    data: Option<QueryData>,
}

#[derive(Default, Deserialize)]
struct QueryData {
    #[serde(default, rename = "estadoCp")]
    estado_cp: serde_json::Value,
    #[serde(default, rename = "estadoRuc")]
    estado_ruc: serde_json::Value,
    #[serde(default, rename = "condDomiRuc")]
    cond_domi_ruc: serde_json::Value,
    #[serde(default, alias = "Observaciones")]
    observaciones: Vec<String>,
}

pub fn consultar(
    ruc: &str,
    tipo: &str,
    serie: &str,
    numero: &str,
    fecha: &str,
    monto: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let ruc = ruc.trim();
    let tipo = tipo.trim();
    let serie = serie.trim();
    let numero = numero.trim();
    let fecha = fecha.trim();
    let monto = monto.trim();
    validate_request(ruc, tipo, serie, numero, fecha, monto)?;

    let client_id = required_env("CONTAB_SUNAT_CLIENT_ID")?;
    let client_secret = required_env("CONTAB_SUNAT_CLIENT_SECRET")?;
    let api_base =
        env::var("CONTAB_SUNAT_API_BASE_URL").unwrap_or_else(|_| DEFAULT_API_BASE.to_owned());
    let token_base =
        env::var("CONTAB_SUNAT_TOKEN_BASE_URL").unwrap_or_else(|_| DEFAULT_TOKEN_BASE.to_owned());
    let token_url = endpoint(&token_base, &[&client_id, "oauth2", "token"])?;
    let query_url = endpoint(&api_base, &[ruc, "validarcomprobante"])?;
    let client = Client::builder().timeout(TIMEOUT).build()?;

    let token: TokenResponse = client
        .post(token_url)
        .form(&[
            ("grant_type", "client_credentials"),
            ("scope", SUNAT_SCOPE),
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
        ])
        .send()?
        .error_for_status()?
        .json()?;
    if token.access_token.is_empty() {
        return Err("SUNAT token response has no access_token".into());
    }

    let request = CpeRequest {
        num_ruc: ruc,
        cod_comp: tipo,
        numero_serie: serie,
        numero,
        fecha_emision: fecha,
        monto,
    };
    let response: QueryResponse = client
        .post(query_url)
        .bearer_auth(token.access_token)
        .json(&request)
        .send()?
        .error_for_status()?
        .json()?;

    write_csv(&mut out, response, &request)?;
    Ok(())
}

fn required_env(name: &str) -> Result<String, Box<dyn Error>> {
    let value = env::var(name).map_err(|_| format!("set {name} in the environment"))?;
    if value.trim().is_empty() {
        return Err(format!("{name} must not be empty").into());
    }
    Ok(value)
}

fn endpoint(base: &str, segments: &[&str]) -> Result<Url, Box<dyn Error>> {
    let mut url = Url::parse(base)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(
            "SUNAT endpoint must be an HTTPS URL without credentials, query, or fragment".into(),
        );
    }
    {
        let mut path = url
            .path_segments_mut()
            .map_err(|_| "SUNAT endpoint URL cannot contain path segments")?;
        path.pop_if_empty();
        for segment in segments {
            path.push(segment);
        }
    }
    Ok(url)
}

fn validate_request(
    ruc: &str,
    tipo: &str,
    serie: &str,
    numero: &str,
    fecha: &str,
    monto: &str,
) -> Result<(), Box<dyn Error>> {
    if ruc.len() != 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("issuer RUC must contain 11 digits".into());
    }
    if tipo.len() != 2 {
        return Err("document type must contain 2 characters".into());
    }
    if serie.is_empty() || numero.is_empty() {
        return Err("document series and number are required".into());
    }
    let date_format = format_description::parse_borrowed::<1>("[day]/[month]/[year]")?;
    Date::parse(fecha, &date_format)
        .map_err(|_| "issue date must be a valid date in dd/MM/yyyy format")?;
    validate_amount(monto)?;
    Ok(())
}

fn validate_amount(monto: &str) -> Result<(), Box<dyn Error>> {
    let mut parts = monto.split('.');
    let integer = parts.next().unwrap_or_default();
    let fraction = parts.next();
    let valid_integer = !integer.is_empty()
        && integer.len() <= 8
        && integer.bytes().all(|byte| byte.is_ascii_digit());
    let valid_fraction = fraction
        .is_none_or(|value| value.len() <= 2 && value.bytes().all(|byte| byte.is_ascii_digit()));
    if !valid_integer || !valid_fraction || parts.next().is_some() {
        return Err("amount must be non-negative with up to 8 integer and 2 decimal digits".into());
    }
    Ok(())
}

fn write_csv(
    out: &mut impl Write,
    response: QueryResponse,
    request: &CpeRequest<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "parity_status",
        "num_ruc",
        "cod_comp",
        "numero_serie",
        "numero",
        "fecha_emision",
        "monto",
        "success",
        "message",
        "error_code",
        "estado_cp",
        "estado_cp_description",
        "estado_ruc",
        "estado_ruc_description",
        "cond_domi_ruc",
        "cond_domi_ruc_description",
        "observation",
    ])?;

    let data = response.data.unwrap_or_default();
    let observations: Vec<&str> = if data.observaciones.is_empty() {
        vec![""]
    } else {
        data.observaciones.iter().map(String::as_str).collect()
    };
    for observation in observations {
        writer.write_record([
            "partial".to_owned(),
            request.num_ruc.to_owned(),
            request.cod_comp.to_owned(),
            request.numero_serie.to_owned(),
            request.numero.to_owned(),
            request.fecha_emision.to_owned(),
            request.monto.to_owned(),
            response.success.to_string(),
            response.message.clone(),
            response.error_code.clone(),
            code_value(&data.estado_cp),
            estado_cp_description(&data.estado_cp).to_owned(),
            code_value(&data.estado_ruc),
            estado_ruc_description(&data.estado_ruc).to_owned(),
            code_value(&data.cond_domi_ruc),
            cond_domi_ruc_description(&data.cond_domi_ruc).to_owned(),
            observation.to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn code_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(value) => value.clone(),
        serde_json::Value::Null => String::new(),
        value => value.to_string(),
    }
}

fn estado_cp_description(value: &serde_json::Value) -> &'static str {
    match code_value(value).as_str() {
        "0" => "NO EXISTE",
        "1" => "ACEPTADO",
        "2" => "ANULADO",
        "3" => "AUTORIZADO",
        "4" => "NO AUTORIZADO",
        _ => "",
    }
}

fn estado_ruc_description(value: &serde_json::Value) -> &'static str {
    match code_value(value).as_str() {
        "00" => "ACTIVO",
        "01" => "BAJA PROVISIONAL",
        "02" => "BAJA PROV. POR OFICIO",
        "03" => "SUSPENSION TEMPORAL",
        "10" => "BAJA DEFINITIVA",
        "11" => "BAJA DE OFICIO",
        "22" => "INHABILITADO-VENT.UNICA",
        _ => "",
    }
}

fn cond_domi_ruc_description(value: &serde_json::Value) -> &'static str {
    match code_value(value).as_str() {
        "00" => "HABIDO",
        "09" => "PENDIENTE",
        "11" => "POR VERIFICAR",
        "12" => "NO HABIDO",
        "20" => "NO HALLADO",
        _ => "",
    }
}
