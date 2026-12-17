use std::env;

/// Each entry is a cxx bridge at `src/ffi/<name>.rs` with its C++ half at `src/ffi/<name>.cc`.
const BRIDGES: &[&str] = &[
    "base",
    "pauli",
    "tableau",
    "gates",
    "tableau_sim",
    "flip_sim",
    "circuit_ops",
    "circuit_analysis",
    "circuit_convert",
    "dem_ops",
    "sampling",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/ffi");
    println!("cargo:rerun-if-changed=include/stim_rs");
    println!("cargo:rerun-if-changed=stim/CMakeLists.txt");
    println!("cargo:rerun-if-changed=stim/src");
    println!("cargo:rerun-if-changed=stim/file_lists");
    println!("cargo:rerun-if-env-changed=STIM_RS_SIMD_WIDTH");

    let simd_width = env::var("STIM_RS_SIMD_WIDTH").ok();
    let target = env::var("TARGET").unwrap();

    // Stim is always optimized: unoptimized Stim is too slow to be useful, even in debug builds.
    let mut cmake_config = cmake::Config::new("stim");
    cmake_config.profile("Release");
    cmake_config.define("BUILD_SHARED_LIBS", "OFF");
    cmake_config.define("CMAKE_DISABLE_FIND_PACKAGE_GTest", "ON");
    cmake_config.define("GTest_FOUND", "FALSE");
    cmake_config.define("CMAKE_DISABLE_FIND_PACKAGE_pybind11", "ON");
    cmake_config.define("pybind11_FOUND", "FALSE");
    cmake_config.define("CMAKE_DISABLE_FIND_PACKAGE_Python", "ON");
    cmake_config.define("Python_FOUND", "FALSE");
    if let Some(width) = simd_width.as_deref() {
        cmake_config.define("SIMD_WIDTH", width);
    }
    let dst = cmake_config.build_target("libstim").build();

    // `build_target` skips the install step, so link straight from cmake's archive directory.
    let out = dst.join("build").join("out");
    println!("cargo:rustc-link-search=native={}", out.display());
    if target.contains("msvc") {
        println!(
            "cargo:rustc-link-search=native={}",
            out.join("Release").display()
        );
        println!("cargo:rustc-link-lib=static=libstim");
    } else {
        println!("cargo:rustc-link-lib=static=stim");
    }

    let mut bridge = cxx_build::bridges(BRIDGES.iter().map(|b| format!("src/ffi/{b}.rs")));
    bridge
        .files(BRIDGES.iter().map(|b| format!("src/ffi/{b}.cc")))
        .std("c++20")
        .define("NDEBUG", None)
        .flag_if_supported("-fno-strict-aliasing")
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-deprecated-copy")
        .include("include");
    if target.contains("msvc") {
        bridge.include("stim/src");
    } else {
        // Treat upstream Stim headers as system includes so warnings inside `stim/src`
        // (such as -Wmissing-field-initializers in template instantiations) do not fire,
        // while keeping warnings enabled for our own shim code.
        bridge.flag("-isystem").flag("stim/src");
    }

    // The shim instantiates Stim templates, so it must agree with libstim about the SIMD width.
    // These flags mirror MACHINE_FLAG in stim/CMakeLists.txt.
    if target.starts_with("x86_64") && !target.contains("msvc") {
        let flags: &[&str] = match simd_width.as_deref() {
            None => &["-march=native"],
            Some("256") => &["-mavx2", "-msse2"],
            Some("128") => &["-mno-avx2", "-msse2"],
            Some("64") => &["-mno-avx2", "-mno-sse2"],
            Some(other) => panic!("STIM_RS_SIMD_WIDTH must be 64, 128 or 256, got {other:?}"),
        };
        for flag in flags {
            bridge.flag(flag);
        }
    }
    bridge.compile("stimrs_ffi");

    // Emitted after the shim so that the linker resolves the shim's references into Stim.
    if target.contains("apple") {
        println!("cargo:rustc-link-lib=dylib=c++");
    } else if !target.contains("msvc") {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
}
