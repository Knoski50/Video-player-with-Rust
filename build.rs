use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/alara.rc");
    println!("cargo:rerun-if-changed=assets/alara.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let target = env::var("TARGET").expect("Cargo target");
    let (mut compiler, resource) = if target.ends_with("-msvc") {
        let resource = output.join("alara.res");
        let mut compiler = Command::new("rc.exe");
        compiler
            .arg("/nologo")
            .arg("/fo")
            .arg(&resource)
            .arg("assets/alara.rc");
        (compiler, resource)
    } else {
        let resource = output.join("alara-resource.o");
        let linker = env::var_os("RUSTC_LINKER");
        let windres = linker.as_ref().and_then(|linker| {
            let linker = PathBuf::from(linker);
            let name = linker.file_name()?.to_str()?;
            let (prefix, _) = name.split_once("gcc")?;
            let suffix = if name.ends_with(".exe") { ".exe" } else { "" };
            Some(linker.with_file_name(format!("{prefix}windres{suffix}")))
        });
        let windres = windres.unwrap_or_else(|| {
            if env::var("HOST").is_ok_and(|host| host.contains("windows")) {
                PathBuf::from("windres")
            } else {
                let arch = target.split('-').next().unwrap_or("x86_64");
                PathBuf::from(format!("{arch}-w64-mingw32-windres"))
            }
        });
        let mut compiler = Command::new(windres);
        compiler
            .args(["assets/alara.rc", "-O", "coff", "-o"])
            .arg(&resource);
        (compiler, resource)
    };
    let status = compiler
        .status()
        .expect("Run the Windows resource compiler");
    assert!(
        status.success(),
        "The Alara Windows resources could not be compiled"
    );
    println!("cargo:rustc-link-arg-bin=alara={}", resource.display());
}
