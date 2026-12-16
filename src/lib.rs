pub mod acerca;
mod cli;
pub mod contabilidad;
pub mod export;
pub mod movements;
pub mod raw;
pub mod sunat_consulta_cpe;
pub mod vouchers;

/// Runs the command line interface with `argv[0]` included.
pub fn run_cli(args: Vec<std::ffi::OsString>) -> i32 {
    cli::run(args)
}
