fn main() {
    // Slint would build this size in for good, and a shell that was used for trying sizes may have it.
    std::env::remove_var("SLINT_SCALE_FACTOR");
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("ui/app.slint compiles");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/logo/anvillm.ico");
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/logo/anvillm.ico").set("ProductName", "AnviLLM");
        // Notifications carry this name.
        resource.set("FileDescription", "AnviLLM");
        resource.compile().expect("the icon can be added to the program");
    }
}
