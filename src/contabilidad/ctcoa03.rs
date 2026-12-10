use super::ctcoa_archive::{self, Archive};
use std::{error::Error, ffi::OsString};

pub fn ejecutar(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    ctcoa_archive::ejecutar(Archive::CreditNotes, args)
}
