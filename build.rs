use std::env;
use std::fs;
use std::path::{Path, PathBuf};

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

/// Writes `contents` to `path` unless the file already holds them, so that unchanged files keep
/// their timestamps and cmake doesn't rebuild them.
fn write_if_changed(path: &Path, contents: &[u8]) {
    if fs::read(path).map(|old| old == contents).unwrap_or(false) {
        return;
    }
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// Copies a directory tree, passing each file's path (relative to `from`) and contents through `edit`.
fn copy_tree(from: &Path, to: &Path, rel: &Path, edit: &dyn Fn(&Path, Vec<u8>) -> Vec<u8>) {
    let dir = from.join(rel);
    for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("reading {}: {e}", dir.display())) {
        let entry = entry.unwrap();
        let rel = rel.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(from, to, &rel, edit);
        } else {
            let contents = fs::read(from.join(&rel)).unwrap();
            write_if_changed(&to.join(&rel), &edit(&rel, contents));
        }
    }
}

/// Replaces the one occurrence of `from` in the text of an upstream file.
fn patch(name: &str, text: &str, from: &str, to: &str) -> String {
    assert!(
        text.matches(from).count() == 1,
        "build.rs: the patch for {name} no longer applies; upstream Stim changed around {from:?}"
    );
    text.replacen(from, to, 1)
}

fn patch_simd_bits(text: &str) -> String {
    let name = "simd_bits.inl";
    let text = patch(
        name,
        text,
        "#include \"stim/mem/simd_util.h\"\n",
        "#include \"stim/mem/simd_util.h\"\n#include \"stim/mem/stim_rs_alloc.h\"\n",
    );
    let text = patch(
        name,
        &text,
        "    void *result = bitword<W>::aligned_malloc(num_u8);\n    memset(result, 0, num_u8);\n",
        concat!(
            "    if (num_u8 < (min_bits >> 3)) {\n",
            "        throw stim_rs_alloc::out_of_memory();\n",
            "    }\n",
            "    stim_rs_alloc::reserve(num_u8);\n",
            "    void *result = bitword<W>::aligned_malloc(num_u8);\n",
            "    if (result == nullptr) {\n",
            "        stim_rs_alloc::release(num_u8);\n",
            "        if (num_u8 != 0) {\n",
            "            throw stim_rs_alloc::out_of_memory();\n",
            "        }\n",
            "        return nullptr;\n",
            "    }\n",
            "    memset(result, 0, num_u8);\n",
        ),
    );
    patch(
        name,
        &text,
        "        bitword<W>::aligned_free(u64);\n",
        "        stim_rs_alloc::release(num_u8_padded());\n        bitword<W>::aligned_free(u64);\n",
    )
}

fn patch_monotonic_buffer(text: &str) -> String {
    let text = format!("#include <cstdint>\n#include <new>\n{text}");
    patch(
        "monotonic_buffer.h",
        &text,
        "        cur.ptr_start = (T *)malloc(alloc_count * sizeof(T));\n",
        concat!(
            "        if (alloc_count > SIZE_MAX / sizeof(T)) {\n",
            "            throw std::bad_alloc();\n",
            "        }\n",
            "        cur.ptr_start = (T *)malloc(alloc_count * sizeof(T));\n",
            "        if (cur.ptr_start == nullptr) {\n",
            "            throw std::bad_alloc();\n",
            "        }\n",
        ),
    )
}

/// Copies the Stim sources into `OUT_DIR`, patching its allocations on the way. The submodule itself
/// is never modified. See `include/stim_rs/alloc.h` for what the patch is for.
fn patched_stim() -> PathBuf {
    let root = PathBuf::from(env::var("OUT_DIR").unwrap()).join("stim-patched");
    let keep = |_: &Path, contents: Vec<u8>| contents;
    write_if_changed(
        &root.join("CMakeLists.txt"),
        &fs::read("stim/CMakeLists.txt").unwrap(),
    );
    copy_tree(
        Path::new("stim/file_lists"),
        &root.join("file_lists"),
        Path::new(""),
        &keep,
    );
    let edit = |rel: &Path, contents: Vec<u8>| {
        let patcher: fn(&str) -> String =
            match rel.to_str().map(|r| r.replace('\\', "/")).as_deref() {
                Some("stim/mem/simd_bits.inl") => patch_simd_bits,
                Some("stim/mem/monotonic_buffer.h") => patch_monotonic_buffer,
                _ => return contents,
            };
        let text = String::from_utf8(contents).unwrap().replace("\r\n", "\n");
        patcher(&text).into_bytes()
    };
    copy_tree(
        Path::new("stim/src"),
        &root.join("src"),
        Path::new(""),
        &edit,
    );
    write_if_changed(
        &root.join("src/stim/mem/stim_rs_alloc.h"),
        &fs::read("include/stim_rs/alloc.h").unwrap(),
    );
    root
}

/// Compiler flags that select Stim's SIMD width under MSVC, which has no `-march=native` and never
/// defines `__SSE2__`. Stim picks its word type from `__AVX2__` and `__SSE2__`. With no width
/// requested, a native build uses AVX2 when the build machine has it and SSE2 otherwise.
fn msvc_simd_flags(target: &str, simd_width: Option<&str>) -> Vec<&'static str> {
    if !(target.contains("msvc") && target.starts_with("x86_64")) {
        return Vec::new();
    }
    let native = env::var("HOST").map(|host| host == target).unwrap_or(false);
    #[cfg(target_arch = "x86_64")]
    let host_has_avx2 = std::arch::is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    let host_has_avx2 = false;
    match simd_width {
        Some("256") => vec!["/arch:AVX2"],
        None if native && host_has_avx2 => vec!["/arch:AVX2"],
        Some("128") | None => vec!["/D__SSE2__=1"],
        Some("64") => Vec::new(),
        Some(other) => panic!("STIM_RS_SIMD_WIDTH must be 64, 128 or 256, got {other:?}"),
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/ffi");
    println!("cargo:rerun-if-changed=include/stim_rs");
    println!("cargo:rerun-if-changed=stim/CMakeLists.txt");
    println!("cargo:rerun-if-changed=stim/src");
    println!("cargo:rerun-if-changed=stim/file_lists");
    println!("cargo:rerun-if-env-changed=STIM_RS_SIMD_WIDTH");

    let stim = patched_stim();
    let stim_src = stim.join("src");

    // An empty value means the same as leaving it unset.
    let simd_width = env::var("STIM_RS_SIMD_WIDTH")
        .ok()
        .filter(|width| !width.is_empty());
    let target = env::var("TARGET").unwrap();

    // Stim is always optimized: unoptimized Stim is too slow to be useful, even in debug builds.
    let mut cmake_config = cmake::Config::new(&stim);
    cmake_config.profile("Release");
    cmake_config.define("BUILD_SHARED_LIBS", "OFF");
    cmake_config.define("CMAKE_DISABLE_FIND_PACKAGE_GTest", "ON");
    cmake_config.define("GTest_FOUND", "FALSE");
    cmake_config.define("CMAKE_DISABLE_FIND_PACKAGE_pybind11", "ON");
    cmake_config.define("pybind11_FOUND", "FALSE");
    cmake_config.define("CMAKE_DISABLE_FIND_PACKAGE_Python", "ON");
    cmake_config.define("Python_FOUND", "FALSE");
    let mut msvc_flags = msvc_simd_flags(&target, simd_width.as_deref());
    if target.contains("msvc") {
        // Neither `cc` nor `cmake` asks MSVC for C++ unwinding. Without it a thrown exception is
        // still caught, but the destructors between the throw and the catch are skipped, which
        // leaks whatever they own (open files, buffers) on every error path.
        msvc_flags.push("/EHsc");
    }
    if target.contains("msvc") {
        for flag in &msvc_flags {
            cmake_config.cxxflag(flag);
        }
    } else if let Some(width) = simd_width.as_deref() {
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
        .file("src/ffi/sysmem.cc")
        .std("c++20")
        .define("NDEBUG", None)
        .flag_if_supported("-fno-strict-aliasing")
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-deprecated-copy")
        .include("include");
    if target.contains("msvc") {
        bridge.include(&stim_src);
    } else {
        // Treat upstream Stim headers as system includes so warnings inside `stim/src`
        // (such as -Wmissing-field-initializers in template instantiations) do not fire,
        // while keeping warnings enabled for our own shim code.
        bridge.flag("-isystem").flag(stim_src.to_str().unwrap());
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
    for flag in &msvc_flags {
        bridge.flag(flag);
    }
    bridge.compile("stimrs_ffi");

    // Emitted after the shim so that the linker resolves the shim's references into Stim.
    if target.contains("apple") {
        println!("cargo:rustc-link-lib=dylib=c++");
    } else if !target.contains("msvc") {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
}
