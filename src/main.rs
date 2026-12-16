fn main() {
    let status = contable::run_cli(std::env::args_os().collect());
    std::process::exit(status);
}
