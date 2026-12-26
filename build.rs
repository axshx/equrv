fn main() {
    println!("cargo:rerun-if-changed=pipewire/bridge.c");
    println!("cargo:rerun-if-changed=pipewire/bridge.h");

    // suppress cargo metadata on the first probe so -lpipewire-0.3 is emitted after equrv_bridge
    let pw = pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("libpipewire-0.3")
        .expect("libpipewire-0.3 development headers not found");

    let mut build = cc::Build::new();
    build.file("pipewire/bridge.c").include("pipewire").flag_if_supported("-Wno-unused-parameter");
    for path in pw.include_paths {
        build.include(path);
    }
    build.compile("equrv_bridge");

    pkg_config::Config::new().probe("libpipewire-0.3").expect("libpipewire-0.3 library not found");
}
