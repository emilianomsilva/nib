fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: cargo run -p toth-etl --example dump -- <pdf>");
        std::process::exit(2);
    };
    let r = match pdf_inspector::process_pdf(std::path::Path::new(&path)) {
        Ok(result) => result,
        Err(err) => {
            eprintln!("failed to inspect {path}: {err}");
            std::process::exit(1);
        }
    };
    let Some(text) = r.markdown else {
        eprintln!("PDF inspector returned no markdown for {path}");
        std::process::exit(1);
    };
    for (i, l) in text.lines().enumerate() {
        let t = l.trim();
        if t.starts_with('#') {
            println!("{i}: {t:?}");
        }
    }
}
