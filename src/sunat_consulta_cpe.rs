use std::{env, error::Error, io::Write, time::Duration};

use quick_xml::{Reader, events::Event};
use reqwest::{Url, blocking::Client};
use serde::{Deserialize, Serialize};
use time::{Date, format_description};

pub(crate) const DEFAULT_API_BASE: &str =
    "https://api.sunat.gob.pe/v1/contribuyente/contribuyentes";
pub(crate) const DEFAULT_TOKEN_BASE: &str =
    "https://api-seguridad.sunat.gob.pe/v1/clientesextranet";
const DEFAULT_SOAP_URL: &str =
    "https://e-factura.sunat.gob.pe/ol-it-wsconsvalidcpe/billValidService";
const SUNAT_SCOPE: &str = "https://api.sunat.gob.pe/v1/contribuyente/contribuyentes";
const SOAP_ACTION: &str = "urn:validaCDPcriterios";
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

pub struct SoapCpeRequest<'a> {
    pub issuer_ruc: &'a str,
    pub document_type: &'a str,
    pub series: &'a str,
    pub number: &'a str,
    pub recipient_document_type: &'a str,
    pub recipient_document_number: &'a str,
    pub issue_date: &'a str,
    pub amount: &'a str,
    pub authorization_number: &'a str,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

struct ApiSettings {
    client_id: String,
    client_secret: String,
    api_base: String,
    token_base: String,
}

impl ApiSettings {
    fn from_env() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            client_id: required_env("CONTAB_SUNAT_CLIENT_ID")?,
            client_secret: required_env("CONTAB_SUNAT_CLIENT_SECRET")?,
            api_base: env::var("CONTAB_SUNAT_API_BASE_URL")
                .unwrap_or_else(|_| DEFAULT_API_BASE.to_owned()),
            token_base: env::var("CONTAB_SUNAT_TOKEN_BASE_URL")
                .unwrap_or_else(|_| DEFAULT_TOKEN_BASE.to_owned()),
        })
    }

    fn for_current_company() -> Result<Self, Box<dyn Error>> {
        let company_ruc = match env::var("CONTAB_SUNAT_RUC") {
            Ok(ruc) => ruc,
            Err(_) if env::var_os("CONTAB_SUNAT_SETTINGS_CSV").is_none() => {
                return Self::from_env();
            }
            Err(_) => {
                return Err("set CONTAB_SUNAT_RUC to select the company SUNAT settings".into());
            }
        };
        let settings =
            crate::contabilidad::ctprxm::service_from_environment("CONSUT", &company_ruc)?
                .ok_or("CONTAB_SUNAT_SETTINGS_CSV is not configured")?;
        let client_id = crate::contabilidad::ctprxm::required_env_value(&settings.client_id_env)?;
        let client_secret =
            crate::contabilidad::ctprxm::required_env_value(&settings.client_secret_env)?;
        Ok(Self {
            client_id,
            client_secret,
            api_base: if settings.api_url.is_empty() {
                DEFAULT_API_BASE.to_owned()
            } else {
                settings.api_url
            },
            token_base: if settings.token_url.is_empty() {
                DEFAULT_TOKEN_BASE.to_owned()
            } else {
                settings.token_url
            },
        })
    }

    fn token_url(&self) -> Result<Url, Box<dyn Error>> {
        endpoint(&self.token_base, &[&self.client_id, "oauth2", "token"])
    }

    fn api_base_url(&self) -> Result<Url, Box<dyn Error>> {
        endpoint(&self.api_base, &[])
    }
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

    let settings = ApiSettings::for_current_company()?;
    let token_url = settings.token_url()?;
    let query_url = endpoint(&settings.api_base, &[ruc, "validarcomprobante"])?;
    let client = Client::builder().timeout(TIMEOUT).build()?;
    let access_token = request_access_token(
        &client,
        &settings.client_id,
        &settings.client_secret,
        token_url,
    )?;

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
        .bearer_auth(access_token)
        .json(&request)
        .send()?
        .error_for_status()?
        .json()?;

    write_csv(&mut out, response, &request)?;
    Ok(())
}

pub fn validar_credenciales_api(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let settings = ApiSettings::from_env()?;
    validar_settings(&settings, &mut out)
}

pub(crate) fn validar_credenciales_api_con(
    client_id: &str,
    client_secret: &str,
    api_base: Option<&str>,
    token_base: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = ApiSettings {
        client_id: client_id.to_owned(),
        client_secret: client_secret.to_owned(),
        api_base: api_base.unwrap_or(DEFAULT_API_BASE).to_owned(),
        token_base: token_base.unwrap_or(DEFAULT_TOKEN_BASE).to_owned(),
    };
    validar_settings(&settings, &mut out)
}

fn validar_settings(settings: &ApiSettings, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    settings.api_base_url()?;
    let client = Client::builder().timeout(TIMEOUT).build()?;
    request_access_token(
        &client,
        &settings.client_id,
        &settings.client_secret,
        settings.token_url()?,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["check", "status", "parity_status", "message"])?;
    writer.write_record([
        "sunat_api_credentials",
        "authorized",
        "partial",
        "SUNAT issued an OAuth access token",
    ])?;
    writer.flush()?;
    Ok(())
}

fn request_access_token(
    client: &Client,
    client_id: &str,
    client_secret: &str,
    token_url: Url,
) -> Result<String, Box<dyn Error>> {
    let token: TokenResponse = client
        .post(token_url)
        .form(&[
            ("grant_type", "client_credentials"),
            ("scope", SUNAT_SCOPE),
            ("client_id", client_id),
            ("client_secret", client_secret),
        ])
        .send()?
        .error_for_status()?
        .json()?;
    if token.access_token.is_empty() {
        return Err("SUNAT token response has no access_token".into());
    }
    Ok(token.access_token)
}

pub fn consultar_soap(
    request: SoapCpeRequest<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let issuer_ruc = request.issuer_ruc.trim();
    let document_type = request.document_type.trim();
    let series = request.series.trim();
    let number = request.number.trim();
    let recipient_document_type = request.recipient_document_type.trim();
    let recipient_document_number = request.recipient_document_number.trim();
    let issue_date = request.issue_date.trim();
    let amount = request.amount.trim();
    let authorization_number = request.authorization_number.trim();
    validate_request(
        issuer_ruc,
        document_type,
        series,
        number,
        issue_date,
        amount,
    )?;
    if recipient_document_type.is_empty() || recipient_document_number.is_empty() {
        return Err("recipient document type and number are required".into());
    }

    let soap_ruc = required_env("CONTAB_SUNAT_SOAP_RUC")?;
    if soap_ruc.len() != 11 || !soap_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("CONTAB_SUNAT_SOAP_RUC must contain 11 digits".into());
    }
    let (username, password) = if env::var_os("CONTAB_SUNAT_SETTINGS_CSV").is_some() {
        let settings = crate::contabilidad::ctprxm::service_from_environment("CONAPI", &soap_ruc)?
            .ok_or("CONTAB_SUNAT_SETTINGS_CSV is not configured")?;
        (
            crate::contabilidad::ctprxm::required_env_value(&settings.sol_username_env)?,
            crate::contabilidad::ctprxm::required_env_value(&settings.sol_password_env)?,
        )
    } else {
        (
            required_env("CONTAB_SUNAT_SOAP_USERNAME")?,
            required_env("CONTAB_SUNAT_SOAP_PASSWORD")?,
        )
    };
    let soap_username = format!("{soap_ruc}{username}");
    let service = env::var("CONTAB_SUNAT_SOAP_URL").unwrap_or_else(|_| DEFAULT_SOAP_URL.to_owned());
    let service_url = endpoint(&service, &[])?;
    let envelope = soap_envelope(
        &soap_username,
        &password,
        &SoapCpeRequest {
            issuer_ruc,
            document_type,
            series,
            number,
            recipient_document_type,
            recipient_document_number,
            issue_date,
            amount,
            authorization_number,
        },
    );
    let client = Client::builder().timeout(TIMEOUT).build()?;
    let response = client
        .post(service_url)
        .header("Content-Type", "text/xml; charset=utf-8")
        .header("SOAPAction", format!("\"{SOAP_ACTION}\""))
        .body(envelope)
        .send()?;
    let status = response.status();
    let body = response.text()?;
    if !status.is_success() {
        let message = parse_soap_reply(&body)
            .map(|reply| {
                if reply.fault.is_empty() {
                    reply.status_message
                } else {
                    reply.fault
                }
            })
            .unwrap_or_default();
        return Err(format!("SUNAT SOAP returned HTTP {}: {message}", status.as_u16()).into());
    }
    let reply = parse_soap_reply(&body)?;

    write_soap_csv(
        &mut out,
        &SoapCpeRequest {
            issuer_ruc,
            document_type,
            series,
            number,
            recipient_document_type,
            recipient_document_number,
            issue_date,
            amount,
            authorization_number,
        },
        &reply,
    )?;
    Ok(())
}

struct SoapReply {
    status_code: String,
    status_message: String,
    fault: String,
}

fn soap_envelope(username: &str, password: &str, request: &SoapCpeRequest<'_>) -> String {
    use quick_xml::escape::escape;

    let xml = |value: &str| escape(value).into_owned();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
<soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\">\
<soap:Header><wsse:Security soap:mustUnderstand=\"1\" \
xmlns:wsse=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd\">\
<wsse:UsernameToken><wsse:Username>{}</wsse:Username>\
<wsse:Password Type=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText\">{}</wsse:Password>\
</wsse:UsernameToken></wsse:Security></soap:Header>\
<soap:Body><validaCDPcriterios xmlns=\"http://service.sunat.gob.pe\">\
<rucEmisor>{}</rucEmisor><tipoCDP>{}</tipoCDP><serieCDP>{}</serieCDP>\
<numeroCDP>{}</numeroCDP><tipoDocIdReceptor>{}</tipoDocIdReceptor>\
<numeroDocIdReceptor>{}</numeroDocIdReceptor><fechaEmision>{}</fechaEmision>\
<importeTotal>{}</importeTotal><nroAutorizacion>{}</nroAutorizacion>\
</validaCDPcriterios></soap:Body></soap:Envelope>",
        xml(username),
        xml(password),
        xml(request.issuer_ruc),
        xml(request.document_type),
        xml(request.series),
        xml(request.number),
        xml(request.recipient_document_type),
        xml(request.recipient_document_number),
        xml(request.issue_date),
        xml(request.amount),
        xml(request.authorization_number),
    )
}

fn parse_soap_reply(body: &str) -> Result<SoapReply, Box<dyn Error>> {
    let mut reader = Reader::from_str(body);
    reader.config_mut().trim_text(true);
    let mut reply = SoapReply {
        status_code: String::new(),
        status_message: String::new(),
        fault: String::new(),
    };
    loop {
        match reader.read_event()? {
            Event::Start(element) => {
                let name = element.local_name();
                let target = if name.as_ref() == "statusCode" {
                    Some(&mut reply.status_code)
                } else if name.as_ref() == "statusMessage" {
                    Some(&mut reply.status_message)
                } else if name.as_ref() == "faultstring" {
                    Some(&mut reply.fault)
                } else {
                    None
                };
                if let Some(target) = target {
                    let text = reader.read_text(element.name())?;
                    *target = quick_xml::escape::unescape(text.as_ref())?.into_owned();
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if reply.status_code.is_empty() && reply.fault.is_empty() {
        return Err("SUNAT SOAP response has no statusCode or faultstring".into());
    }
    Ok(reply)
}

fn write_soap_csv(
    out: &mut impl Write,
    request: &SoapCpeRequest<'_>,
    reply: &SoapReply,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "parity_status",
        "issuer_ruc",
        "document_type",
        "series",
        "number",
        "recipient_document_type",
        "recipient_document_number",
        "issue_date",
        "amount",
        "authorization_number",
        "status_code",
        "status_message",
    ])?;
    writer.write_record([
        "partial",
        request.issuer_ruc,
        request.document_type,
        request.series,
        request.number,
        request.recipient_document_type,
        request.recipient_document_number,
        request.issue_date,
        request.amount,
        request.authorization_number,
        &reply.status_code,
        &reply.status_message,
    ])?;
    writer.flush()?;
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
