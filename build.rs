fn main() {
    println!("cargo:rerun-if-changed=assets/fono.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/fono.ico")
        .set("ProductName", "Fono")
        .set("FileDescription", "Fono – Microphone and soundboard")
        .compile()
        .expect("Windows-Ressourcen");
}
