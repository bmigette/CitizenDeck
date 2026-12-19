fn main() {
    // The UI is embedded with rust-embed; make sure the folder exists so debug builds compile
    // before the first `npm run build`.
    let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../dist");
    if !dist.exists() {
        let _ = std::fs::create_dir_all(&dist);
    }
    tauri_build::build()
}
