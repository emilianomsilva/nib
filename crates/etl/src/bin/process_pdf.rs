//! Process one supported document and emit the versioned ETL JSON contract.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: toth-etl <path> [--chunk-size <chars>]");
        std::process::exit(2);
    };
    let mut options = toth_etl::ExtractOptions::default();
    while let Some(arg) = args.next() {
        if arg == "--chunk-size" {
            let Some(value) = args.next() else {
                eprintln!("--chunk-size requires a positive integer");
                std::process::exit(2);
            };
            options.limits.max_chunk_chars = match value.parse() {
                Ok(v) if v > 0 => v,
                _ => {
                    eprintln!("--chunk-size must be a positive integer");
                    std::process::exit(2);
                }
            };
        } else {
            eprintln!("unknown argument: {arg}");
            std::process::exit(2);
        }
    }
    match toth_etl::extract_path(PathBuf::from(path), &options) {
        Ok(document) => match serde_json::to_string_pretty(&document) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("serialization error: {error}");
                std::process::exit(1);
            }
        },
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
