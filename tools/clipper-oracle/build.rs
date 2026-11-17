fn main() {
    let lib = "D:/kelvin/ref/kicad/thirdparty/clipper2/Clipper2Lib";
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include(format!("{lib}/include"))
        .define("USINGZ", None)
        .file(format!("{lib}/src/clipper.engine.cpp"))
        .file(format!("{lib}/src/clipper.offset.cpp"))
        .file(format!("{lib}/src/clipper.rectclip.cpp"))
        .file("cpp/oracle.cpp")
        .opt_level(2);
    if build.get_compiler().is_like_msvc() {
        build.flag("/EHsc");
    }
    build.compile("clipper_oracle");
    println!("cargo:rerun-if-changed=cpp/oracle.cpp");
    println!("cargo:rerun-if-changed=build.rs");
}
