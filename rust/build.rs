fn main() {
    println!("cargo:rerun-if-changed=assets/allium.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/allium.ico", "1");
        res.set("ProductName", "Allium");
        res.set("FileDescription", "Allium");
        if let Err(err) = res.compile() {
            // Sans icône l'application marche quand même.
            println!("cargo:warning=icône non intégrée : {err}");
        }
    }
}
