#[test]
fn shader_wgsl_validates() {
    let source = include_str!("../src/shader.wgsl");
    let mut frontend = naga::front::wgsl::Frontend::new();
    let module = frontend.parse(source).expect("WGSL parse error");
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .expect("WGSL validation error");
}
