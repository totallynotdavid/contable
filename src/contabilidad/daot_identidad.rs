use crate::contabilidad::anexos::PdbIdentity;

pub(crate) struct RevisionIdentidad {
    pub(crate) ruc: String,
    pub(crate) nombre: String,
    pub(crate) tipo_persona: String,
    pub(crate) conflicto: bool,
    pub(crate) estado: &'static str,
    pub(crate) pjsr: &'static str,
    pub(crate) pnsn: &'static str,
    pub(crate) pnsdoc: &'static str,
}

pub(crate) fn revisar_identidad(
    identidad: Option<&PdbIdentity>,
    ruc_archivado: &str,
    nombre_archivado: &str,
    mut conflicto: bool,
) -> RevisionIdentidad {
    let tipo_persona = identidad
        .map(|value| value.person_type.trim())
        .unwrap_or_default();
    let ruc_actual = identidad
        .map(|value| value.ruc.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or(ruc_archivado.trim());
    let nombre_actual = identidad
        .map(|value| value.name.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or(nombre_archivado.trim());
    if !ruc_archivado.trim().is_empty()
        && !ruc_actual.is_empty()
        && ruc_archivado.trim() != ruc_actual
    {
        conflicto = true;
    }
    if !nombre_archivado.trim().is_empty()
        && !nombre_actual.is_empty()
        && nombre_archivado.trim() != nombre_actual
    {
        conflicto = true;
    }

    let pjsr = if tipo_persona == "J" && ruc_actual.is_empty() {
        "S"
    } else {
        ""
    };
    let pnsn = if tipo_persona == "N"
        && identidad.is_some_and(|value| {
            value.paternal_surname.trim().is_empty()
                || value.maternal_surname.trim().is_empty()
                || value.given_names.trim().is_empty()
        }) {
        "S"
    } else {
        ""
    };
    let pnsdoc = if tipo_persona == "N"
        && ruc_actual.is_empty()
        && identidad.is_some_and(|value| {
            value.identity_document_type.trim().is_empty()
                || value.identity_document_number.trim().is_empty()
        }) {
        "S"
    } else {
        ""
    };
    let estado = if identidad.is_none() || tipo_persona.is_empty() {
        "missing-person-data"
    } else if !matches!(tipo_persona, "J" | "N") {
        "unsupported-person-type"
    } else if pjsr == "S" || pnsn == "S" || pnsdoc == "S" {
        "needs-correction"
    } else if conflicto {
        "identity-conflict"
    } else {
        "complete"
    };

    RevisionIdentidad {
        ruc: ruc_actual.to_owned(),
        nombre: nombre_actual.to_owned(),
        tipo_persona: tipo_persona.to_owned(),
        conflicto,
        estado,
        pjsr,
        pnsn,
        pnsdoc,
    }
}
