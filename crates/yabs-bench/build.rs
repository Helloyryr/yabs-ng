fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let opt_level = std::env::var("OPT_LEVEL").expect("Cargo supplies OPT_LEVEL");
    println!("cargo:rustc-env=YABS_ENGINE_OPT_LEVEL={opt_level}");
}
