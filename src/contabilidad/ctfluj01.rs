use crate::{
    contabilidad::areas,
    vouchers::{column, deleted},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const FLOW_HEADERS: [&str; 7] = [
    "record_type",
    "rubric_code",
    "rubric_name",
    "activity_code",
    "sign",
    "area_code",
    "area_description",
];
const ACTIVITY_HEADERS: [&str; 2] = ["code", "name"];
const LIST_HEADERS: [&str; 7] = [
    "rubric_code",
    "rubric_name",
    "activity_code",
    "activity_name",
    "sign",
    "area_code",
    "area_description",
];

#[derive(Clone)]
pub(crate) struct Rubric {
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) activity_code: String,
    pub(crate) sign: String,
}

#[derive(Clone)]
pub(crate) struct RubricArea {
    pub(crate) rubric_code: String,
    pub(crate) area_code: String,
    pub(crate) description: String,
}

#[derive(Default)]
pub(crate) struct Flow {
    pub(crate) rubrics: BTreeMap<String, Rubric>,
    pub(crate) areas: BTreeMap<(String, String), RubricArea>,
}

pub(crate) type Activities = BTreeMap<String, String>;

pub fn importar_actividades(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let table_column = column(&headers, "TCOD")?;
    let code_column = column(&headers, "TCLAVE")?;
    let name_column = column(&headers, "TDESCRI")?;
    let mut activities = Activities::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if deleted(&record[deleted_column])? || record[table_column].trim() != "27" {
            continue;
        }
        let row = index + 2;
        let code = record[code_column].trim().to_owned();
        let name = record[name_column].trim().to_owned();
        validate_activity_code(&code).map_err(|error| format!("row {row}: {error}"))?;
        validate_name(&name, "activity name").map_err(|error| format!("row {row}: {error}"))?;
        if activities.insert(code.clone(), name).is_some() {
            return Err(format!("row {row}: duplicate cash-flow activity {code}").into());
        }
    }
    if activities.is_empty() {
        return Err("Table 27 contains no active cash-flow activities".into());
    }
    write_activities(&activities, out)
}

pub fn importar_rubros(
    rubric_path: &Path,
    area_detail_path: &Path,
    activities_path: &Path,
    areas_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let activities = read_activities(&fs::read(activities_path)?)?;
    let area_names = areas::load(&fs::read(areas_path)?)?;
    let mut flow = Flow::default();

    let mut reader = csv::Reader::from_path(rubric_path)?;
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let code_column = column(&headers, "FE_CCODRUB")?;
    let name_column = column(&headers, "FE_CNOMRUB")?;
    let activity_column = column(&headers, "FE_CTIPACT")?;
    let sign_column = column(&headers, "FE_CSIGNO")?;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if deleted(&record[deleted_column])? {
            continue;
        }
        let row = index + 2;
        let rubric = Rubric {
            code: record[code_column].trim().to_owned(),
            name: record[name_column].trim().to_owned(),
            activity_code: record[activity_column].trim().to_owned(),
            sign: record[sign_column].trim().to_owned(),
        };
        validate_rubric(&rubric, &activities).map_err(|error| format!("row {row}: {error}"))?;
        if flow
            .rubrics
            .insert(rubric.code.clone(), rubric.clone())
            .is_some()
        {
            return Err(format!("row {row}: duplicate cash-flow rubric {}", rubric.code).into());
        }
    }

    let mut reader = csv::Reader::from_path(area_detail_path)?;
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let rubric_column = column(&headers, "FA_CCODRUB")?;
    let area_column = column(&headers, "FA_CCODARE")?;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if deleted(&record[deleted_column])? {
            continue;
        }
        let row = index + 2;
        let rubric_code = record[rubric_column].trim().to_owned();
        let area_code = record[area_column].trim().to_owned();
        let rubric = flow
            .rubrics
            .get(&rubric_code)
            .ok_or_else(|| format!("row {row}: area points to unknown rubric {rubric_code}"))?;
        validate_area_assignment(rubric, &area_code)?;
        let description = area_names
            .get(&area_code)
            .ok_or_else(|| format!("row {row}: unknown area {area_code}"))?
            .clone();
        let detail = RubricArea {
            rubric_code: rubric_code.clone(),
            area_code: area_code.clone(),
            description,
        };
        if flow
            .areas
            .insert((rubric_code.clone(), area_code.clone()), detail)
            .is_some()
        {
            return Err(
                format!("row {row}: duplicate area {area_code} for rubric {rubric_code}").into(),
            );
        }
    }
    write_flow(&flow, out)
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_flow(&Flow::default(), out)
}

pub fn agregar(
    path: &Path,
    activities_path: &Path,
    code: &str,
    name: &str,
    activity_code: &str,
    sign: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let activities = read_activities(&fs::read(activities_path)?)?;
    let mut flow = read_flow(&fs::read(path)?)?;
    let rubric = rubric(code, name, activity_code, sign);
    validate_rubric(&rubric, &activities)?;
    if flow.rubrics.contains_key(code) {
        return Err(format!("cash-flow rubric {code} already exists").into());
    }
    flow.rubrics.insert(code.to_owned(), rubric);
    write_flow(&flow, out)
}

pub fn modificar(
    path: &Path,
    activities_path: &Path,
    code: &str,
    name: &str,
    activity_code: &str,
    sign: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let activities = read_activities(&fs::read(activities_path)?)?;
    let mut flow = read_flow(&fs::read(path)?)?;
    if !flow.rubrics.contains_key(code) {
        return Err(format!("cash-flow rubric {code} not found").into());
    }
    let rubric = rubric(code, name, activity_code, sign);
    validate_rubric(&rubric, &activities)?;
    flow.rubrics.insert(code.to_owned(), rubric);
    write_flow(&flow, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut flow = read_flow(&fs::read(path)?)?;
    if flow.rubrics.remove(code).is_none() {
        return Err(format!("cash-flow rubric {code} not found").into());
    }
    flow.areas.retain(|(rubric_code, _), _| rubric_code != code);
    write_flow(&flow, out)
}

pub fn listar(
    path: &Path,
    activities_path: &Path,
    order: &str,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let flow = read_flow(&fs::read(path)?)?;
    let activities = read_activities(&fs::read(activities_path)?)?;
    let mut rubrics = flow.rubrics.values().collect::<Vec<_>>();
    match order {
        "codigo" => rubrics.sort_by(|a, b| a.code.cmp(&b.code)),
        "descripcion" => rubrics.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.code.cmp(&b.code))
        }),
        _ => return Err("rubric order must be codigo or descripcion".into()),
    }
    let query = query.to_lowercase();
    let selected = rubrics
        .into_iter()
        .filter(|rubric| matches_query(&flow, rubric, &activities, &query))
        .collect::<Vec<_>>();
    write_listing(&flow, &activities, selected, out)
}

pub fn consultar(
    path: &Path,
    activities_path: &Path,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let flow = read_flow(&fs::read(path)?)?;
    let activities = read_activities(&fs::read(activities_path)?)?;
    let rubric = flow
        .rubrics
        .get(code)
        .ok_or_else(|| format!("cash-flow rubric {code} not found"))?;
    write_listing(&flow, &activities, vec![rubric], out)
}

pub(crate) fn read_flow(data: &[u8]) -> Result<Flow, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(FLOW_HEADERS) {
        return Err(format!("cash-flow columns must be {}", FLOW_HEADERS.join(",")).into());
    }
    let mut flow = Flow::default();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = index + 2;
        if record.len() != FLOW_HEADERS.len() {
            return Err(format!("row {row}: expected seven cash-flow fields").into());
        }
        match &record[0] {
            "rubric" => {
                if !record[5].is_empty() || !record[6].is_empty() {
                    return Err(format!("row {row}: rubric rows cannot contain area fields").into());
                }
                let item = rubric(&record[1], &record[2], &record[3], &record[4]);
                validate_rubric_fields(&item).map_err(|error| format!("row {row}: {error}"))?;
                if flow
                    .rubrics
                    .insert(item.code.clone(), item.clone())
                    .is_some()
                {
                    return Err(
                        format!("row {row}: duplicate cash-flow rubric {}", item.code).into(),
                    );
                }
            }
            "area" => {
                if record.iter().skip(2).take(3).any(|value| !value.is_empty()) {
                    return Err(format!("row {row}: area rows cannot contain rubric fields").into());
                }
                let item = RubricArea {
                    rubric_code: record[1].to_owned(),
                    area_code: record[5].to_owned(),
                    description: record[6].to_owned(),
                };
                validate_code(&item.rubric_code, "rubric")
                    .and_then(|()| validate_area_code(&item.area_code))
                    .and_then(|()| validate_name(&item.description, "area description"))
                    .map_err(|error| format!("row {row}: {error}"))?;
                if flow
                    .areas
                    .insert(
                        (item.rubric_code.clone(), item.area_code.clone()),
                        item.clone(),
                    )
                    .is_some()
                {
                    return Err(format!(
                        "row {row}: duplicate area {} for rubric {}",
                        item.area_code, item.rubric_code
                    )
                    .into());
                }
            }
            kind => return Err(format!("row {row}: invalid record type {kind}").into()),
        }
    }
    for detail in flow.areas.values() {
        let parent = flow
            .rubrics
            .get(&detail.rubric_code)
            .ok_or_else(|| format!("area points to unknown rubric {}", detail.rubric_code))?;
        validate_area_assignment(parent, &detail.area_code)?;
    }
    Ok(flow)
}

pub(crate) fn validate_csv(data: &[u8]) -> Result<(), Box<dyn Error>> {
    read_flow(data).map(|_| ())
}

pub(crate) fn write_flow(flow: &Flow, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(FLOW_HEADERS)?;
    for item in flow.rubrics.values() {
        writer.write_record([
            "rubric",
            item.code.as_str(),
            item.name.as_str(),
            item.activity_code.as_str(),
            item.sign.as_str(),
            "",
            "",
        ])?;
    }
    for item in flow.areas.values() {
        writer.write_record([
            "area",
            item.rubric_code.as_str(),
            "",
            "",
            "",
            item.area_code.as_str(),
            item.description.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn read_activities(data: &[u8]) -> Result<Activities, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(ACTIVITY_HEADERS) {
        return Err("cash-flow activity columns must be code,name".into());
    }
    let mut activities = Activities::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != ACTIVITY_HEADERS.len() {
            return Err(format!("row {}: expected two activity fields", index + 2).into());
        }
        let code = record[0].trim().to_owned();
        let name = record[1].trim().to_owned();
        validate_activity_code(&code).map_err(|error| format!("row {}: {error}", index + 2))?;
        validate_name(&name, "activity name")
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if activities.insert(code.clone(), name).is_some() {
            return Err(format!("row {}: duplicate cash-flow activity {code}", index + 2).into());
        }
    }
    Ok(activities)
}

fn write_activities(activities: &Activities, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ACTIVITY_HEADERS)?;
    for (code, name) in activities {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_rubric(rubric: &Rubric, activities: &Activities) -> Result<(), Box<dyn Error>> {
    validate_rubric_fields(rubric)?;
    if !rubric.activity_code.is_empty() && !activities.contains_key(&rubric.activity_code) {
        return Err(format!(
            "unknown Table 27 cash-flow activity {}",
            rubric.activity_code
        )
        .into());
    }
    Ok(())
}

fn validate_rubric_fields(rubric: &Rubric) -> Result<(), Box<dyn Error>> {
    validate_code(&rubric.code, "rubric")?;
    validate_name(&rubric.name, "rubric name")?;
    if rubric.activity_code.is_empty() && special_rubric(&rubric.code) {
        // These manual-defined lines combine activity totals or carry opening
        // and inflation values instead of belonging to one Table 27 activity.
    } else {
        validate_activity_code(&rubric.activity_code)?;
    }
    if !matches!(rubric.sign.as_str(), "+" | "-") {
        return Err("rubric sign must be + or -".into());
    }
    Ok(())
}

pub(crate) fn validate_area_assignment(
    rubric: &Rubric,
    area_code: &str,
) -> Result<(), Box<dyn Error>> {
    validate_area_code(area_code)?;
    if has_no_areas(&rubric.code) {
        return Err(format!(
            "rubric {} is a title or total and cannot have areas",
            rubric.code
        )
        .into());
    }
    Ok(())
}

pub(crate) fn has_no_areas(code: &str) -> bool {
    special_rubric(code) || code.ends_with("00") || code.ends_with("99")
}

fn special_rubric(code: &str) -> bool {
    matches!(code, "2001" | "2101B" | "2101G" | "2201G")
}

pub(crate) fn validate_area_code(code: &str) -> Result<(), Box<dyn Error>> {
    validate_bounded_code(code, "area", 3)
}

fn validate_activity_code(code: &str) -> Result<(), Box<dyn Error>> {
    validate_bounded_code(code, "cash-flow activity", 2)
}

fn validate_code(code: &str, label: &str) -> Result<(), Box<dyn Error>> {
    validate_bounded_code(code, label, 5)
}

fn validate_bounded_code(code: &str, label: &str, max: usize) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > max || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err(
            format!("{label} code must contain one to {max} ASCII letters or digits").into(),
        );
    }
    Ok(())
}

fn validate_name(name: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if name.trim().is_empty() || name.chars().count() > 60 || name.contains(['\n', '\r']) {
        return Err(format!("{label} must contain 1 to 60 characters on one line").into());
    }
    Ok(())
}

fn rubric(code: &str, name: &str, activity_code: &str, sign: &str) -> Rubric {
    Rubric {
        code: code.to_owned(),
        name: name.to_owned(),
        activity_code: activity_code.to_owned(),
        sign: sign.to_owned(),
    }
}

fn matches_query(flow: &Flow, rubric: &Rubric, activities: &Activities, query: &str) -> bool {
    query.is_empty()
        || rubric.code.to_lowercase().contains(query)
        || rubric.name.to_lowercase().contains(query)
        || rubric.activity_code.to_lowercase().contains(query)
        || activities
            .get(&rubric.activity_code)
            .is_some_and(|name| name.to_lowercase().contains(query))
        || rubric.sign.to_lowercase().contains(query)
        || flow.areas.values().any(|area| {
            area.rubric_code == rubric.code
                && (area.area_code.to_lowercase().contains(query)
                    || area.description.to_lowercase().contains(query))
        })
}

fn write_listing(
    flow: &Flow,
    activities: &Activities,
    rubrics: Vec<&Rubric>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(LIST_HEADERS)?;
    for rubric in rubrics {
        let activity = match activities.get(&rubric.activity_code) {
            Some(activity) => activity.as_str(),
            None if rubric.activity_code.is_empty() && special_rubric(&rubric.code) => "",
            None => {
                return Err(format!(
                    "unknown Table 27 cash-flow activity {}",
                    rubric.activity_code
                )
                .into());
            }
        };
        let details = flow
            .areas
            .values()
            .filter(|area| area.rubric_code == rubric.code)
            .collect::<Vec<_>>();
        if details.is_empty() {
            writer.write_record([
                rubric.code.as_str(),
                rubric.name.as_str(),
                rubric.activity_code.as_str(),
                activity,
                rubric.sign.as_str(),
                "",
                "",
            ])?;
        } else {
            for detail in details {
                writer.write_record([
                    rubric.code.as_str(),
                    rubric.name.as_str(),
                    rubric.activity_code.as_str(),
                    activity,
                    rubric.sign.as_str(),
                    detail.area_code.as_str(),
                    detail.description.as_str(),
                ])?;
            }
        }
    }
    writer.flush()?;
    Ok(())
}
