fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winres::WindowsResource::new()
            .set_icon("assets/matr.ico")
            .set("ProductName", "Matr")
            .set("FileDescription", "Matr rain overlay")
            .compile()
            .expect("failed to embed Matr icon");
    }
}
