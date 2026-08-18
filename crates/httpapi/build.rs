use std::path::Path;

fn main() {
    let dist = Path::new("../../frontend/dist");
    if !dist.exists() {
        let _ = std::fs::create_dir_all(dist);
        let index = dist.join("index.html");
        if !index.exists() {
            let _ = std::fs::write(&index, "<!DOCTYPE html><html><body>Toth</body></html>");
        }
    }
    println!("cargo:rerun-if-changed=../../frontend/dist");
}
