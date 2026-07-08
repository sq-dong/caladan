extern crate bindgen;
extern crate build_deps;

use std::env;
use std::fs::canonicalize;
use std::path::{Path, PathBuf};

use anyhow::Context;
use std::process::Command;

fn rerun_if_changed(root_dir: &Path) -> anyhow::Result<()> {
    build_deps::rerun_if_changed_paths(
        canonicalize("./build.rs")
            .context("canonicalize error")?
            .to_str()
            .unwrap(),
    )
    .map_err(|e| anyhow::anyhow!("failed to add rerun command: {:?}", e))?;

    let inc_glob = format!("{}/inc/**", root_dir.to_str().unwrap());
    build_deps::rerun_if_changed_paths(&inc_glob)
        .map_err(|e| anyhow::anyhow!("failed to add rerun command: {:?}", e))?;

    let shim_glob = format!("{}/shim/*.a", root_dir.to_str().unwrap());
    build_deps::rerun_if_changed_paths(&shim_glob)
        .map_err(|e| anyhow::anyhow!("failed to add rerun command: {:?}", e))?;

    let static_lib_glob = format!("{}/*.a", root_dir.to_str().unwrap());
    build_deps::rerun_if_changed_paths(&static_lib_glob)
        .map_err(|e| anyhow::anyhow!("failed to add rerun command: {:?}", e))?;

    Ok(())
}

// consult shared.mk for other libraries... sorry y'all.
fn consult_makefile(
    root_dir: &Path,
    search_dirs: &mut Vec<PathBuf>,
    static_libs: &mut Vec<String>,
    dyn_libs: &mut Vec<String>,
) -> anyhow::Result<()> {
    let output = Command::new("make")
        .args([
            "-f",
            &format!("{}/Makefile", root_dir.to_str().unwrap()),
            "print-RUNTIME_LIBS",
            &format!("ROOT_PATH={}", root_dir.to_str().unwrap()),
        ])
        .output()
        .context("failed to run `make`")?;

    for t in String::from_utf8_lossy(&output.stdout).split_whitespace() {
        if t.starts_with("-L") {
            let canonicalized =
                canonicalize(t.replace("-L", "")).context("failed to canonicalize dir")?;
            search_dirs.push(canonicalized);
        } else if t.starts_with("-l:lib") {
            static_libs.push(t.replace("-l:lib", "").replace(".a", ""));
        } else if t.ends_with(".a") {
            let archive = canonicalize(t).context("failed to canonicalize archive")?;
            if let Some(parent) = archive.parent() {
                search_dirs.push(parent.to_path_buf());
            }
            if let Some(stem) = archive.file_stem().and_then(|s| s.to_str()) {
                let name = stem.strip_prefix("lib").unwrap_or(stem);
                static_libs.push(name.to_string());
            }
        } else if t == "-lmlx5" || t == "-libverbs" || t.starts_with("-lspdk") {
            static_libs.push(t.replace("-l", ""));
        } else if t == "-lpthread" {
        } else if t.starts_with("-l") {
            dyn_libs.push(t.replace("-l", ""));
        }
    }

    Ok(())
}

fn linker_arguments(root_dir: &Path) -> anyhow::Result<()> {
    let mut static_libs = vec![
        "base".to_string(),
        "net".to_string(),
        "runtime".to_string(),
        "shim".to_string(),
    ];
    let mut dyn_libs = vec![];
    let mut search_paths = vec![root_dir.to_path_buf(), root_dir.join("shim")];

    consult_makefile(root_dir, &mut search_paths, &mut static_libs, &mut dyn_libs)?;

    for searchd in search_paths {
        println!("cargo::rustc-link-search={}", searchd.to_str().unwrap());
    }
    println!("cargo::rustc-link-search=/usr/lib/x86_64-linux-gnu/");
    for static_lib in static_libs {
        println!("cargo::rustc-link-lib=static={}", static_lib);
    }
    for dyn_lib in dyn_libs {
        println!("cargo::rustc-link-lib={}", dyn_lib);
    }

    Ok(())
}

fn configure_bindgen_env() {
    if let Ok(path) = env::var("PATH") {
        if !path.starts_with("/usr/bin:") {
            env::set_var("PATH", format!("/usr/bin:{}", path));
        }
    }

    if env::var("LIBCLANG_PATH").is_err() {
        const DEFAULT_LIBCLANG: &str = "/usr/lib/llvm-18/lib";
        if Path::new(DEFAULT_LIBCLANG).join("libclang.so").exists()
            || Path::new(DEFAULT_LIBCLANG).join("libclang.so.1").exists()
        {
            env::set_var("LIBCLANG_PATH", DEFAULT_LIBCLANG);
        }
    }
}

fn gen_bindings(root_dir: &Path) -> anyhow::Result<()> {
    configure_bindgen_env();

    // The bindgen::Builder is the main entry point
    // to bindgen, and lets you build up options for
    // the resulting bindings.
    let inc_dir = root_dir.join("inc");
    let bindings = bindgen::Builder::default()
        .clang_arg(format!("-I{}", inc_dir.to_str().unwrap()))
        .clang_arg("-fheinous-gnu-extensions")
        // The input header we would like to generate
        // bindings for.
        .header("shenango.h")
        .blocklist_function("q.cvt(_r)?")
        .blocklist_function("strtold")
        .generate_comments(false)
        // Finish the builder and generate the bindings.
        .generate()
        // Unwrap the Result and panic on failure.
        .context("Unable to generate bindings")?;

    // Write the bindings to the $OUT_DIR/bindings.rs file.
    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .context("failed to write bindings!")
}

fn main() -> anyhow::Result<()> {
    let root_dir = canonicalize("../../").context("failed to canonicalize root dir")?;
    rerun_if_changed(&root_dir)?;

    // Tell cargo to tell rustc to use the link script
    let link_script_path = root_dir.join("base/base.ld");
    println!(
        "cargo::rustc-link-arg=-T{}",
        link_script_path.to_str().unwrap()
    );

    // emmit linker arguments
    linker_arguments(&root_dir)?;

    gen_bindings(&root_dir)?;

    Ok(())
}
