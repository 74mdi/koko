fn main() {
    if let Err(e) = koko_ui::run() {
        eprintln!("koko: {e}");
        std::process::exit(1);
    }
}
