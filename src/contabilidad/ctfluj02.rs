use crate::contabilidad::{areas, ctfluj01};
use std::{error::Error, fs, io::Write, path::Path};

const DETAIL_HEADERS: [&str; 3] = ["rubric_code", "area_code", "area_description"];

pub fn asignar(
    flow_path: &Path,
    areas_path: &Path,
    rubric_code: &str,
    area_code: &str,
    description: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut flow = ctfluj01::read_flow(&fs::read(flow_path)?)?;
    let area_names = areas::load(&fs::read(areas_path)?)?;
    let rubric = flow
        .rubrics
        .get(rubric_code)
        .ok_or_else(|| format!("cash-flow rubric {rubric_code} not found"))?;
    ctfluj01::validate_area_assignment(rubric, area_code)?;
    let default_description = area_names
        .get(area_code)
        .ok_or_else(|| format!("area {area_code} not found"))?;
    let description = description.unwrap_or(default_description);
    validate_description(description)?;
    let key = (rubric_code.to_owned(), area_code.to_owned());
    if flow.areas.contains_key(&key) {
        return Err(format!("area {area_code} is already assigned to rubric {rubric_code}").into());
    }
    flow.areas.insert(
        key,
        ctfluj01::RubricArea {
            rubric_code: rubric_code.to_owned(),
            area_code: area_code.to_owned(),
            description: description.to_owned(),
        },
    );
    ctfluj01::write_flow(&flow, out)
}

pub fn modificar(
    flow_path: &Path,
    areas_path: &Path,
    rubric_code: &str,
    area_code: &str,
    description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut flow = ctfluj01::read_flow(&fs::read(flow_path)?)?;
    let area_names = areas::load(&fs::read(areas_path)?)?;
    if !area_names.contains_key(area_code) {
        return Err(format!("area {area_code} not found").into());
    }
    let detail = flow
        .areas
        .get_mut(&(rubric_code.to_owned(), area_code.to_owned()))
        .ok_or_else(|| format!("area {area_code} is not assigned to rubric {rubric_code}"))?;
    validate_description(description)?;
    detail.description = description.to_owned();
    ctfluj01::write_flow(&flow, out)
}

pub fn eliminar(
    flow_path: &Path,
    rubric_code: &str,
    area_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut flow = ctfluj01::read_flow(&fs::read(flow_path)?)?;
    if flow
        .areas
        .remove(&(rubric_code.to_owned(), area_code.to_owned()))
        .is_none()
    {
        return Err(format!("area {area_code} is not assigned to rubric {rubric_code}").into());
    }
    ctfluj01::write_flow(&flow, out)
}

pub fn listar(flow_path: &Path, rubric_code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let flow = ctfluj01::read_flow(&fs::read(flow_path)?)?;
    if !flow.rubrics.contains_key(rubric_code) {
        return Err(format!("cash-flow rubric {rubric_code} not found").into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(DETAIL_HEADERS)?;
    for detail in flow
        .areas
        .values()
        .filter(|detail| detail.rubric_code == rubric_code)
    {
        writer.write_record([
            detail.rubric_code.as_str(),
            detail.area_code.as_str(),
            detail.description.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_description(description: &str) -> Result<(), Box<dyn Error>> {
    if description.trim().is_empty()
        || description.chars().count() > 60
        || description.contains(['\n', '\r'])
    {
        return Err("area description must contain 1 to 60 characters on one line".into());
    }
    Ok(())
}
