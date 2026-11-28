use sf3k_io::CURRENT_FORMAT_VERSION;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        println!(
            "sf3k-cli (M0 scaffold) - format version {CURRENT_FORMAT_VERSION}"
        );
        return;
    }
    eprintln!("unknown command: {}", args[0]);
    std::process::exit(2);
}
