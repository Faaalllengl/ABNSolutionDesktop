use std::{env, path::Path};

fn main() {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        eprintln!("usage: pdfium_parity <pdfium.dll> <document.pdf>");
        std::process::exit(2);
    }
    let rows =
        abn_solution_desktop_lib::pdf_import::parse_pdf(Path::new(&args[1]), Path::new(&args[0]))
            .unwrap_or_else(|error| {
                eprintln!("{:?}: {}", error.code, error.message);
                std::process::exit(1);
            });
    println!(
        "{}",
        serde_json::to_string_pretty(&rows).expect("rows serialize")
    );
}
