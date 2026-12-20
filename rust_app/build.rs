use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../index.html");
    println!("cargo:rerun-if-changed=../gallery.js");
    println!("cargo:rerun-if-changed=../gallery");
    println!("cargo:rerun-if-changed=../app/christmas_tree.ico");
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.manifest");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_obj = out_dir.join("app_res.o");

    let status = Command::new("windres")
        .args(["app.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status()
        .expect("Failed to run windres");
    assert!(status.success(), "windres failed");

    println!("cargo:rustc-link-arg={}", res_obj.display());
}
