fn main() {
    std::env::remove_var("SLINT_SCALE_FACTOR");
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/tune.slint", config).expect("ui/tune.slint compiles");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../assets/logo/anvillm.ico").set("ProductName", "AnviLLM");
        resource.set("FileDescription", "AnviLLM Auto tune");
        resource.compile().expect("the icon can be added to the program");
    }
}
