use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_libmupdf)");
    println!("cargo:rerun-if-changed=csrc/mupdf_shim.c");
    println!("cargo:rerun-if-changed=build.rs");

    let mut include_dirs: Vec<String> = Vec::new();
    let mut lib_dirs: Vec<String> = Vec::new();
    let mut found_mupdf = false;

    if let Ok(out) = Command::new("pkg-config")
        .args(["--cflags", "--libs", "mupdf"])
        .output()
    {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for tok in stdout.split_whitespace() {
                if let Some(dir) = tok.strip_prefix("-I") {
                    include_dirs.push(dir.to_string());
                } else if let Some(dir) = tok.strip_prefix("-L") {
                    lib_dirs.push(dir.to_string());
                }
            }
            found_mupdf = true;
        }
    }

    if !found_mupdf
        && Path::new("/usr/include/mupdf/fitz.h").exists()
        && (Path::new("/usr/lib/libmupdf.so").exists()
            || Path::new("/usr/lib64/libmupdf.so").exists()
            || Path::new("/usr/lib/x86_64-linux-gnu/libmupdf.so").exists())
    {
        found_mupdf = true;
    }

    if found_mupdf {
        let mut build = cc::Build::new();
        build.file("csrc/mupdf_shim.c").opt_level(3);
        for dir in &include_dirs {
            build.include(dir);
        }
        build.compile("aether_mupdf_shim");

        for dir in &lib_dirs {
            println!("cargo:rustc-link-search=native={}", dir);
        }
        println!("cargo:rustc-link-lib=mupdf");
        println!("cargo:rustc-cfg=has_libmupdf");
    } else {
        println!(
            "cargo:warning=libmupdf headers/library not found; building aether-pdf with CLI fallback (mutool/pdftoppm)"
        );
    }
}
