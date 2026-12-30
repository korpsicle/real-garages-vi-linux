use std::path::{Path, PathBuf};

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    for dir in [
        "port",
        "tests",
        "sdk/vise/include",
        "sdk/pengvin-mod/include",
    ] {
        println!("cargo::rerun-if-changed={dir}");
    }
    for var in ["CXX", "CXXFLAGS"] {
        println!("cargo::rerun-if-env-changed={var}");
    }

    let plugin = make_build(&root)
        .file("port/entry.cpp")
        .file("port/phone.cpp")
        .file("port/pictures.cpp")
        .file("port/platform.cpp")
        .file("port/rgvi_jammer.cpp")
        .file("port/rgvi_loadout.cpp")
        .file("port/rgvi_perf.cpp")
        .file("port/ttpf.cpp")
        .file("port/vehicle_search.cpp")
        .compile_intermediates();
    make_build(&root)
        .objects(&plugin)
        .compile("real_garages_vi_cpp");
    link("cargo::rustc-cdylib-link-arg", "real_garages_vi_cpp");
    println!("cargo::rustc-cdylib-link-arg=-Wl,-z,defs");

    // tests/plugin.rs: the same objects against the fake VISE of tests/fake_vise.cpp.
    make_build(&root)
        .objects(&plugin)
        .file("tests/fake_vise.cpp")
        .compile("real_garages_vi_test");
    link("cargo::rustc-link-arg-tests", "real_garages_vi_test");
    println!("cargo::rustc-link-arg-tests=-rdynamic");
}

fn link(kind: &str, name: &str) {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let archive = out.join(format!("lib{name}.a"));
    for arg in [
        "-Wl,--whole-archive",
        &archive.display().to_string(),
        "-Wl,--no-whole-archive",
        "-lstdc++",
    ] {
        println!("{kind}={arg}");
    }
}

fn make_build(root: &Path) -> cc::Build {
    let mut b = cc::Build::new();
    b.cpp(true)
        .std("c++20")
        .opt_level(2)
        .debug(false)
        .cargo_metadata(false)
        .include("port")
        .include("sdk/pengvin-mod/include")
        .include("sdk/vise/include")
        .flag("-fPIC")
        .flag("-fvisibility=hidden")
        .flag("-fno-gnu-unique")
        .flag("-fno-omit-frame-pointer")
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Wno-unused-parameter")
        .flag("-Wno-missing-field-initializers")
        .flag(format!("-ffile-prefix-map={}=.", root.display()));
    b
}
