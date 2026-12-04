use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=data/waysole.gresource.xml");
    println!("cargo:rerun-if-changed=artwork/waysole-osc11.svg");

    let target = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR is not set"))
        .join("waysole.gresource");
    let status = Command::new("glib-compile-resources")
        .args(["data/waysole.gresource.xml", "--sourcedir=."])
        .arg("--target")
        .arg(target)
        .status()
        .expect("failed to run glib-compile-resources");
    assert!(status.success(), "failed to compile application resources");
}
