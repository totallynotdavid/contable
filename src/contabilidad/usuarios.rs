use argon2::password_hash::{PasswordHash, rand_core::OsRng};
use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use csv::{ReaderBuilder, Writer};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

const USER_HEADERS: [&str; 5] = ["user_code", "name", "role", "password_hash", "_deleted"];
const PROGRAM_HEADERS: [&str; 4] = ["user_code", "program_code", "allowed", "_deleted"];
const COMPANY_HEADERS: [&str; 3] = ["user_code", "company_code", "_deleted"];

#[derive(Clone)]
struct User {
    code: String,
    name: String,
    role: String,
    password_hash: String,
    deleted: bool,
}

#[derive(Clone)]
struct ProgramGrant {
    user_code: String,
    program_code: String,
    allowed: String,
    deleted: bool,
}

#[derive(Clone)]
struct CompanyGrant {
    user_code: String,
    company_code: String,
    deleted: bool,
}

fn user_code(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.len() > 5
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("user code must contain 1 to 5 letters or digits".into());
    }
    Ok(())
}

fn role(value: &str) -> Result<&'static str, Box<dyn Error>> {
    match value.to_ascii_lowercase().as_str() {
        "master" => Ok("Master"),
        "supervisor" => Ok("Supervisor"),
        "operador" | "operator" => Ok("Operador"),
        _ => Err("role must be master, supervisor, or operador".into()),
    }
}

fn validate_name(value: &str) -> Result<(), Box<dyn Error>> {
    if value.trim().is_empty() || value.chars().count() > 40 || value.chars().any(char::is_control)
    {
        return Err("name must contain 1 to 40 characters on one line".into());
    }
    Ok(())
}

fn validate_program(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.len() > 20
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("program code must contain 1 to 20 letters or digits".into());
    }
    Ok(())
}

fn validate_password(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.len() > 8
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("password must contain 1 to 8 letters or digits".into());
    }
    Ok(())
}

fn deleted(value: &str, row: usize) -> Result<bool, Box<dyn Error>> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("row {row}: _deleted must be true or false").into()),
    }
}

fn read_users(path: &Path) -> Result<Vec<User>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    if reader.headers()?.iter().ne(USER_HEADERS) {
        return Err(format!("user columns must be {}", USER_HEADERS.join(",")).into());
    }
    let mut users = Vec::new();
    let mut codes = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != USER_HEADERS.len() {
            return Err(
                format!("row {}: expected {} fields", index + 2, USER_HEADERS.len()).into(),
            );
        }
        user_code(&row[0]).map_err(|error| format!("row {}: {error}", index + 2))?;
        validate_name(&row[1]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let normalized_role =
            role(&row[2]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let hash = PasswordHash::new(&row[3])
            .map_err(|_| format!("row {}: password_hash is not a valid PHC hash", index + 2))?;
        if hash.algorithm.as_str() != "argon2id" {
            return Err(format!("row {}: password_hash must use Argon2id", index + 2).into());
        }
        if !codes.insert(row[0].to_owned()) {
            return Err(format!("row {}: duplicate user code {}", index + 2, &row[0]).into());
        }
        users.push(User {
            code: row[0].to_owned(),
            name: row[1].to_owned(),
            role: normalized_role.to_owned(),
            password_hash: row[3].to_owned(),
            deleted: deleted(&row[4], index + 2)?,
        });
    }
    Ok(users)
}

fn read_program_grants(path: &Path) -> Result<Vec<ProgramGrant>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    if reader.headers()?.iter().ne(PROGRAM_HEADERS) {
        return Err(format!(
            "program access columns must be {}",
            PROGRAM_HEADERS.join(",")
        )
        .into());
    }
    let mut grants = Vec::new();
    let mut keys = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != PROGRAM_HEADERS.len() {
            return Err(format!(
                "row {}: expected {} fields",
                index + 2,
                PROGRAM_HEADERS.len()
            )
            .into());
        }
        user_code(&row[0]).map_err(|error| format!("row {}: {error}", index + 2))?;
        validate_program(&row[1]).map_err(|error| format!("row {}: {error}", index + 2))?;
        if !matches!(row[2].as_ref(), "S" | "N") {
            return Err(format!("row {}: allowed must be S or N", index + 2).into());
        }
        if !keys.insert((row[0].to_owned(), row[1].to_owned())) {
            return Err(format!("row {}: duplicate user/program grant", index + 2).into());
        }
        grants.push(ProgramGrant {
            user_code: row[0].to_owned(),
            program_code: row[1].to_owned(),
            allowed: row[2].to_owned(),
            deleted: deleted(&row[3], index + 2)?,
        });
    }
    Ok(grants)
}

fn read_company_grants(path: &Path) -> Result<Vec<CompanyGrant>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    if reader.headers()?.iter().ne(COMPANY_HEADERS) {
        return Err(format!(
            "company access columns must be {}",
            COMPANY_HEADERS.join(",")
        )
        .into());
    }
    let mut grants = Vec::new();
    let mut keys = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != COMPANY_HEADERS.len() {
            return Err(format!(
                "row {}: expected {} fields",
                index + 2,
                COMPANY_HEADERS.len()
            )
            .into());
        }
        user_code(&row[0]).map_err(|error| format!("row {}: {error}", index + 2))?;
        validate_company_code(&row[1]).map_err(|error| format!("row {}: {error}", index + 2))?;
        if !keys.insert((row[0].to_owned(), row[1].to_owned())) {
            return Err(format!("row {}: duplicate user/company assignment", index + 2).into());
        }
        grants.push(CompanyGrant {
            user_code: row[0].to_owned(),
            company_code: row[1].to_owned(),
            deleted: deleted(&row[2], index + 2)?,
        });
    }
    Ok(grants)
}

fn validate_company_code(value: &str) -> Result<(), Box<dyn Error>> {
    if value.len() != 2 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("company code must contain two letters or digits".into());
    }
    Ok(())
}

fn active_user<'a>(users: &'a [User], code: &str) -> Result<&'a User, Box<dyn Error>> {
    users
        .iter()
        .find(|user| user.code == code && !user.deleted)
        .ok_or_else(|| format!("active user {code} not found").into())
}

fn hash_password(password: &str) -> Result<String, Box<dyn Error>> {
    validate_password(password)?;
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

fn prompt_new_password() -> Result<String, Box<dyn Error>> {
    let password = rpassword::prompt_password("Password: ")?;
    validate_password(&password)?;
    let confirmation = rpassword::prompt_password("Confirm password: ")?;
    if password != confirmation {
        return Err("passwords do not match".into());
    }
    Ok(password)
}

fn write_new(path: &Path, data: &[u8], inputs: &[&Path]) -> Result<(), Box<dyn Error>> {
    if inputs.iter().any(|input| input == &path) {
        return Err("output path must differ from every input path".into());
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(error) = file.write_all(data).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error.into());
    }
    Ok(())
}

fn write_users(path: &Path, users: &[User], input: &Path) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(USER_HEADERS)?;
    for user in users {
        writer.write_record([
            user.code.as_str(),
            user.name.as_str(),
            user.role.as_str(),
            user.password_hash.as_str(),
            if user.deleted { "true" } else { "false" },
        ])?;
    }
    write_new(path, &writer.into_inner()?, &[input])
}

fn write_program_grants(
    path: &Path,
    grants: &[ProgramGrant],
    inputs: &[&Path],
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(PROGRAM_HEADERS)?;
    for grant in grants {
        writer.write_record([
            grant.user_code.as_str(),
            grant.program_code.as_str(),
            grant.allowed.as_str(),
            if grant.deleted { "true" } else { "false" },
        ])?;
    }
    write_new(path, &writer.into_inner()?, inputs)
}

fn write_company_grants(
    path: &Path,
    grants: &[CompanyGrant],
    inputs: &[&Path],
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(COMPANY_HEADERS)?;
    for grant in grants {
        writer.write_record([
            grant.user_code.as_str(),
            grant.company_code.as_str(),
            if grant.deleted { "true" } else { "false" },
        ])?;
    }
    write_new(path, &writer.into_inner()?, inputs)
}

fn initialize(path: &Path, headers: &[&str]) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(headers)?;
    write_new(path, &writer.into_inner()?, &[])
}

fn print_users(
    users: &[User],
    query: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(["user_code", "name", "role", "active"])?;
    for user in users.iter().filter(|user| !user.deleted) {
        if query.is_some_and(|query| {
            !user.code.contains(query) && !user.name.to_lowercase().contains(&query.to_lowercase())
        }) {
            continue;
        }
        writer.write_record([
            user.code.as_str(),
            user.name.as_str(),
            user.role.as_str(),
            "true",
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn print_programs(
    users: &[User],
    grants: &[ProgramGrant],
    selected_user: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let user_names: HashMap<_, _> = users
        .iter()
        .filter(|user| !user.deleted)
        .map(|user| (user.code.as_str(), user.name.as_str()))
        .collect();
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(["user_code", "name", "program_code", "allowed"])?;
    for grant in grants.iter().filter(|grant| !grant.deleted) {
        if selected_user.is_some_and(|selected| grant.user_code != selected) {
            continue;
        }
        let Some(name) = user_names.get(grant.user_code.as_str()) else {
            continue;
        };
        writer.write_record([
            grant.user_code.as_str(),
            name,
            grant.program_code.as_str(),
            grant.allowed.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn print_companies(
    users: &[User],
    grants: &[CompanyGrant],
    selected_user: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let user_names: HashMap<_, _> = users
        .iter()
        .filter(|user| !user.deleted)
        .map(|user| (user.code.as_str(), user.name.as_str()))
        .collect();
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(["user_code", "name", "company_code"])?;
    for grant in grants.iter().filter(|grant| !grant.deleted) {
        if selected_user.is_some_and(|selected| grant.user_code != selected) {
            continue;
        }
        let Some(name) = user_names.get(grant.user_code.as_str()) else {
            continue;
        };
        writer.write_record([grant.user_code.as_str(), name, grant.company_code.as_str()])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_company_exists(path: &Path, company_code: &str) -> Result<(), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = headers
        .iter()
        .position(|name| name == "company_code")
        .ok_or("company catalog is missing company_code")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let mut found = false;
    let mut seen = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of company fields", index + 2).into());
        }
        let row_code = row
            .get(code)
            .ok_or("company row has the wrong number of fields")?;
        validate_company_code(row_code).map_err(|error| format!("row {}: {error}", index + 2))?;
        if !seen.insert(row_code.to_owned()) {
            return Err(format!("row {}: duplicate company code {row_code}", index + 2).into());
        }
        let is_deleted = deleted_column
            .map(|column| deleted(&row[column], index + 2))
            .transpose()?
            .unwrap_or(false);
        found |= row_code == company_code && !is_deleted;
    }
    if !found {
        return Err(format!("active company {company_code} not found").into());
    }
    Ok(())
}

fn set_program_grant(
    users_path: &Path,
    grants_path: &Path,
    output: &Path,
    code: &str,
    program: &str,
    allowed: &str,
) -> Result<(), Box<dyn Error>> {
    user_code(code)?;
    validate_program(program)?;
    if !matches!(allowed, "S" | "N") {
        return Err("allowed must be S or N".into());
    }
    let users = read_users(users_path)?;
    if active_user(&users, code)?.role != "Operador" {
        return Err("program access can be assigned only to an operator".into());
    }
    let mut grants = read_program_grants(grants_path)?;
    if let Some(grant) = grants
        .iter_mut()
        .find(|grant| grant.user_code == code && grant.program_code == program)
    {
        grant.allowed = allowed.to_owned();
        grant.deleted = false;
    } else {
        grants.push(ProgramGrant {
            user_code: code.to_owned(),
            program_code: program.to_owned(),
            allowed: allowed.to_owned(),
            deleted: false,
        });
    }
    write_program_grants(output, &grants, &[users_path, grants_path])
}

fn remove_program_grant(
    grants_path: &Path,
    output: &Path,
    code: &str,
    program: &str,
) -> Result<(), Box<dyn Error>> {
    user_code(code)?;
    validate_program(program)?;
    let mut grants = read_program_grants(grants_path)?;
    let before = grants.len();
    grants.retain(|grant| grant.user_code != code || grant.program_code != program);
    if grants.len() == before {
        return Err("user/program grant not found".into());
    }
    write_program_grants(output, &grants, &[grants_path])
}

fn add_company_grant(
    users_path: &Path,
    catalog_path: &Path,
    grants_path: &Path,
    output: &Path,
    code: &str,
    company: &str,
) -> Result<(), Box<dyn Error>> {
    user_code(code)?;
    validate_company_code(company)?;
    let users = read_users(users_path)?;
    active_user(&users, code)?;
    validate_company_exists(catalog_path, company)?;
    let mut grants = read_company_grants(grants_path)?;
    if let Some(grant) = grants
        .iter_mut()
        .find(|grant| grant.user_code == code && grant.company_code == company)
    {
        if !grant.deleted {
            return Err("user/company assignment already exists".into());
        }
        grant.deleted = false;
    } else {
        grants.push(CompanyGrant {
            user_code: code.to_owned(),
            company_code: company.to_owned(),
            deleted: false,
        });
    }
    write_company_grants(output, &grants, &[users_path, catalog_path, grants_path])
}

fn remove_company_grant(
    grants_path: &Path,
    output: &Path,
    code: &str,
    company: &str,
) -> Result<(), Box<dyn Error>> {
    let mut grants = read_company_grants(grants_path)?;
    let before = grants.len();
    grants.retain(|grant| grant.user_code != code || grant.company_code != company);
    if grants.len() == before {
        return Err("user/company assignment not found".into());
    }
    write_company_grants(output, &grants, &[grants_path])
}

fn modify_company_grant(
    users_path: &Path,
    catalog_path: &Path,
    grants_path: &Path,
    output: &Path,
    old_user: &str,
    old_company: &str,
    new_user: &str,
    new_company: &str,
) -> Result<(), Box<dyn Error>> {
    user_code(old_user)?;
    user_code(new_user)?;
    validate_company_code(old_company)?;
    validate_company_code(new_company)?;
    let users = read_users(users_path)?;
    active_user(&users, old_user)?;
    active_user(&users, new_user)?;
    validate_company_exists(catalog_path, new_company)?;
    let mut grants = read_company_grants(grants_path)?;
    let source = grants
        .iter()
        .position(|grant| {
            !grant.deleted && grant.user_code == old_user && grant.company_code == old_company
        })
        .ok_or("active user/company assignment not found")?;
    if grants.iter().enumerate().any(|(index, grant)| {
        index != source && grant.user_code == new_user && grant.company_code == new_company
    }) {
        return Err("user/company assignment already exists".into());
    }
    grants[source].user_code = new_user.to_owned();
    grants[source].company_code = new_company.to_owned();
    write_company_grants(output, &grants, &[users_path, catalog_path, grants_path])
}

fn authenticate(users: &[User], code: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let user = active_user(users, code)?;
    let parsed = PasswordHash::new(&user.password_hash)?;
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .map_err(|_| "invalid user code or password")?;
    Ok(())
}

fn require_args(
    args: &[std::ffi::OsString],
    count: usize,
    usage: &str,
) -> Result<(), Box<dyn Error>> {
    if args.len() != count {
        return Err(usage.into());
    }
    Ok(())
}

fn text<'a>(args: &'a [std::ffi::OsString], index: usize) -> Result<&'a str, Box<dyn Error>> {
    args.get(index)
        .and_then(|arg| arg.to_str())
        .ok_or_else(|| "arguments must be valid UTF-8".into())
}

fn path(args: &[std::ffi::OsString], index: usize) -> Result<&Path, Box<dyn Error>> {
    args.get(index)
        .map(Path::new)
        .ok_or_else(|| "missing path argument".into())
}

pub fn run(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    let usage = "usuarios inicializar USERS.csv | listar USERS.csv [QUERY] | consultar USERS.csv CODE | agregar USERS.csv OUT.csv CODE NAME ROLE | modificar USERS.csv OUT.csv CODE NAME ROLE | eliminar USERS.csv OUT.csv CODE | cambiar-clave USERS.csv OUT.csv CODE | autenticar USERS.csv CODE | autorizar USERS.csv PROGRAMS.csv COMPANY_ACCESS.csv USER PROGRAM_CODE COMPANY_CODE | programas inicializar|listar|asignar|eliminar ... | companias inicializar|listar|asignar|eliminar ...";
    let command = text(args, 0).unwrap_or("");
    match command {
        "inicializar" => {
            require_args(args, 2, "usuarios inicializar USERS.csv")?;
            initialize(path(args, 1)?, &USER_HEADERS)
        }
        "listar" => {
            if !(2..=3).contains(&args.len()) {
                return Err("usuarios listar USERS.csv [QUERY]".into());
            }
            print_users(
                &read_users(path(args, 1)?)?,
                args.get(2).and_then(|value| value.to_str()),
                io::stdout().lock(),
            )
        }
        "consultar" => {
            require_args(args, 3, "usuarios consultar USERS.csv CODE")?;
            let code = text(args, 2)?;
            let users = read_users(path(args, 1)?)?;
            let user = active_user(&users, code)?;
            let mut writer = Writer::from_writer(io::stdout().lock());
            writer.write_record(["user_code", "name", "role", "active"])?;
            writer.write_record([
                user.code.as_str(),
                user.name.as_str(),
                user.role.as_str(),
                "true",
            ])?;
            writer.flush()?;
            Ok(())
        }
        "agregar" => {
            require_args(args, 6, "usuarios agregar USERS.csv OUT.csv CODE NAME ROLE")?;
            let input = path(args, 1)?;
            let output = path(args, 2)?;
            let code = text(args, 3)?;
            let name = text(args, 4)?;
            user_code(code)?;
            validate_name(name)?;
            let role = role(text(args, 5)?)?;
            let mut users = read_users(input)?;
            if users.iter().any(|user| user.code == code) {
                return Err(format!("user code {code} already exists").into());
            }
            let password = prompt_new_password()?;
            users.push(User {
                code: code.to_owned(),
                name: name.to_owned(),
                role: role.to_owned(),
                password_hash: hash_password(&password)?,
                deleted: false,
            });
            write_users(output, &users, input)
        }
        "modificar" => {
            require_args(
                args,
                6,
                "usuarios modificar USERS.csv OUT.csv CODE NAME ROLE",
            )?;
            let input = path(args, 1)?;
            let output = path(args, 2)?;
            let code = text(args, 3)?;
            let name = text(args, 4)?;
            user_code(code)?;
            validate_name(name)?;
            let role = role(text(args, 5)?)?;
            let mut users = read_users(input)?;
            let user = users
                .iter_mut()
                .find(|user| user.code == code && !user.deleted)
                .ok_or("active user not found")?;
            user.name = name.to_owned();
            user.role = role.to_owned();
            write_users(output, &users, input)
        }
        "eliminar" => {
            require_args(args, 4, "usuarios eliminar USERS.csv OUT.csv CODE")?;
            let input = path(args, 1)?;
            let output = path(args, 2)?;
            let code = text(args, 3)?;
            let mut users = read_users(input)?;
            let user = users
                .iter_mut()
                .find(|user| user.code == code && !user.deleted)
                .ok_or("active user not found")?;
            user.deleted = true;
            write_users(output, &users, input)
        }
        "cambiar-clave" => {
            require_args(args, 4, "usuarios cambiar-clave USERS.csv OUT.csv CODE")?;
            let input = path(args, 1)?;
            let output = path(args, 2)?;
            let code = text(args, 3)?;
            let mut users = read_users(input)?;
            let user = users
                .iter_mut()
                .find(|user| user.code == code && !user.deleted)
                .ok_or("active user not found")?;
            let password = prompt_new_password()?;
            user.password_hash = hash_password(&password)?;
            write_users(output, &users, input)
        }
        "autenticar" => {
            require_args(args, 3, "usuarios autenticar USERS.csv CODE")?;
            let password = rpassword::prompt_password("Password: ")?;
            let users = read_users(path(args, 1)?)?;
            authenticate(&users, text(args, 2)?, &password)?;
            let user = active_user(&users, text(args, 2)?)?;
            let mut writer = Writer::from_writer(io::stdout().lock());
            writer.write_record(["user_code", "name", "role"])?;
            writer.write_record([user.code.as_str(), user.name.as_str(), user.role.as_str()])?;
            writer.flush()?;
            Ok(())
        }
        "autorizar" => {
            require_args(
                args,
                7,
                "usuarios autorizar USERS.csv PROGRAMS.csv COMPANY_ACCESS.csv USER PROGRAM_CODE COMPANY_CODE",
            )?;
            let users = read_users(path(args, 1)?)?;
            let programs = read_program_grants(path(args, 2)?)?;
            let companies = read_company_grants(path(args, 3)?)?;
            let code = text(args, 4)?;
            let password = rpassword::prompt_password("Password: ")?;
            authenticate(&users, code, &password)?;
            if !can_access(
                &users,
                &programs,
                &companies,
                code,
                text(args, 5)?,
                text(args, 6)?,
            )? {
                return Err("access denied for this program and company".into());
            }
            let mut writer = Writer::from_writer(io::stdout().lock());
            writer.write_record(["user_code", "program_code", "company_code", "access"])?;
            writer.write_record([code, text(args, 5)?, text(args, 6)?, "S"])?;
            writer.flush()?;
            Ok(())
        }
        "programas" => run_programs(&args[1..]),
        "companias" => run_companies(&args[1..]),
        "help" | "--help" => Err(usage.into()),
        _ => Err(usage.into()),
    }
}

fn run_programs(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    let command = text(args, 0)?;
    match command {
        "inicializar" => {
            require_args(args, 2, "usuarios programas inicializar ACCESS.csv")?;
            initialize(path(args, 1)?, &PROGRAM_HEADERS)
        }
        "listar" => {
            if !(3..=4).contains(&args.len()) {
                return Err("usuarios programas listar USERS.csv ACCESS.csv [USER]".into());
            }
            let users = read_users(path(args, 1)?)?;
            let grants = read_program_grants(path(args, 2)?)?;
            print_programs(
                &users,
                &grants,
                args.get(3).and_then(|value| value.to_str()),
                io::stdout().lock(),
            )
        }
        "asignar" => {
            require_args(
                args,
                7,
                "usuarios programas asignar USERS.csv ACCESS.csv OUT.csv USER PROGRAM_CODE S|N",
            )?;
            set_program_grant(
                path(args, 1)?,
                path(args, 2)?,
                path(args, 3)?,
                text(args, 4)?,
                text(args, 5)?,
                text(args, 6)?,
            )
        }
        "eliminar" => {
            require_args(
                args,
                5,
                "usuarios programas eliminar ACCESS.csv OUT.csv USER PROGRAM_CODE",
            )?;
            remove_program_grant(
                path(args, 1)?,
                path(args, 2)?,
                text(args, 3)?,
                text(args, 4)?,
            )
        }
        _ => Err("usuarios programas inicializar|listar|asignar|eliminar ...".into()),
    }
}

fn run_companies(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    let command = text(args, 0)?;
    match command {
        "inicializar" => {
            require_args(args, 2, "usuarios companias inicializar ACCESS.csv")?;
            initialize(path(args, 1)?, &COMPANY_HEADERS)
        }
        "listar" => {
            if !(3..=4).contains(&args.len()) {
                return Err("usuarios companias listar USERS.csv ACCESS.csv [USER]".into());
            }
            let users = read_users(path(args, 1)?)?;
            let grants = read_company_grants(path(args, 2)?)?;
            print_companies(
                &users,
                &grants,
                args.get(3).and_then(|value| value.to_str()),
                io::stdout().lock(),
            )
        }
        "consultar" => {
            require_args(
                args,
                5,
                "usuarios companias consultar USERS.csv ACCESS.csv USER COMPANY_CODE",
            )?;
            let users = read_users(path(args, 1)?)?;
            let user = active_user(&users, text(args, 3)?)?;
            let grants = read_company_grants(path(args, 2)?)?;
            let company = text(args, 4)?;
            let grant = grants
                .iter()
                .find(|grant| {
                    !grant.deleted && grant.user_code == user.code && grant.company_code == company
                })
                .ok_or("active user/company assignment not found")?;
            let mut writer = Writer::from_writer(io::stdout().lock());
            writer.write_record(["user_code", "name", "company_code"])?;
            writer.write_record([
                user.code.as_str(),
                user.name.as_str(),
                grant.company_code.as_str(),
            ])?;
            writer.flush()?;
            Ok(())
        }
        "asignar" => {
            require_args(
                args,
                7,
                "usuarios companias asignar USERS.csv COMPANIES.csv ACCESS.csv OUT.csv USER COMPANY_CODE",
            )?;
            add_company_grant(
                path(args, 1)?,
                path(args, 2)?,
                path(args, 3)?,
                path(args, 4)?,
                text(args, 5)?,
                text(args, 6)?,
            )
        }
        "modificar" => {
            require_args(
                args,
                9,
                "usuarios companias modificar USERS.csv COMPANIES.csv ACCESS.csv OUT.csv OLD_USER OLD_COMPANY NEW_USER NEW_COMPANY",
            )?;
            modify_company_grant(
                path(args, 1)?,
                path(args, 2)?,
                path(args, 3)?,
                path(args, 4)?,
                text(args, 5)?,
                text(args, 6)?,
                text(args, 7)?,
                text(args, 8)?,
            )
        }
        "eliminar" => {
            require_args(
                args,
                5,
                "usuarios companias eliminar ACCESS.csv OUT.csv USER COMPANY_CODE",
            )?;
            remove_company_grant(
                path(args, 1)?,
                path(args, 2)?,
                text(args, 3)?,
                text(args, 4)?,
            )
        }
        _ => Err("usuarios companias inicializar|listar|asignar|eliminar ...".into()),
    }
}

fn can_access(
    users: &[User],
    programs: &[ProgramGrant],
    companies: &[CompanyGrant],
    code: &str,
    program: &str,
    company: &str,
) -> Result<bool, Box<dyn Error>> {
    validate_program(program)?;
    validate_company_code(company)?;
    let user = active_user(users, code)?;
    let company_allowed = companies
        .iter()
        .any(|grant| !grant.deleted && grant.user_code == code && grant.company_code == company);
    if !company_allowed {
        return Ok(false);
    }
    Ok(user.role != "Operador"
        || programs.iter().any(|grant| {
            !grant.deleted
                && grant.user_code == code
                && grant.program_code == program
                && grant.allowed == "S"
        }))
}
