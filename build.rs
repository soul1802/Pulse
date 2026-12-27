fn main() {
    println!("cargo:rerun-if-changed=assets/Pulse.ico");
    println!("cargo:rerun-if-changed=assets/Pulse.manifest");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/Pulse.ico")
        .set_manifest_file("assets/Pulse.manifest")
        .set("FileDescription", "Pulse — Системный монитор")
        .set("ProductName", "Pulse");
    res.compile().expect("Windows resource compiler");
}
