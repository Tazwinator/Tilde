fn main() {
    // The word database is not in git (see resources/content.db.pin). Without
    // it, tauri-build's own error is a bare "resource path doesn't exist", so
    // say how to get it.
    let db = std::path::Path::new("resources/content.db");
    println!("cargo:rerun-if-changed=resources/content.db");
    println!("cargo:rerun-if-changed=resources/content.db.pin");
    if !db.exists() {
        panic!(
            "\n\nsrc-tauri/resources/content.db is missing. Fetch it with\n\n    ./scripts/fetch-content-db.sh\n\n(or build it: cargo run --release -p tilde-pipeline)\n"
        );
    }
    tauri_build::build()
}
