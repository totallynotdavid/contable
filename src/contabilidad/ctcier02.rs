use crate::contabilidad::ctcier01;
use std::{error::Error, io::Write, path::Path};

pub fn emitir(path: &Path, sequence: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let sequence = ctcier01::number(sequence, 3, "sequence")?;
    let rules: Vec<_> = ctcier01::read(path)?
        .into_iter()
        .filter(|rule| rule.sequence == sequence)
        .collect();
    if rules.is_empty() {
        return Err(format!("closing sequence {sequence} not found").into());
    }
    ctcier01::write(&rules, out)
}
