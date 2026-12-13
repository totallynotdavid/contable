pub use super::carga_inicial::{EntryInput, agregar, eliminar, listar, modificar};

pub fn imprimir(
    path: &std::path::Path,
    out: impl std::io::Write,
) -> Result<(), Box<dyn std::error::Error>> {
    listar(path, "", out)
}
