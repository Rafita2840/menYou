//! Gives menyou-settings.exe its icon (assets/settings.ico) when built for Windows on Windows.

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("set by Cargo");
    let icon = std::path::Path::new(&manifest).join("../../assets/settings.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let for_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    // Resources need Windows' resource compiler; a check from another system skips them.
    if !(for_windows && cfg!(windows)) {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("set by Cargo"));
    let rc = out.join("icon.rc");
    let path = icon.display().to_string().replace('\\', "\\\\");
    std::fs::write(&rc, format!("1 ICON \"{path}\"\n")).expect("write icon.rc");
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_optional()
        .expect("compile the icon resource");
}
