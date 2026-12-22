use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=apps");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sysroot = Command::new(env::var_os("RUSTC").unwrap())
        .args(["--print", "sysroot"])
        .output()
        .unwrap();
    let linker = PathBuf::from(String::from_utf8(sysroot.stdout).unwrap().trim())
        .join("lib/rustlib")
        .join(env::var("HOST").unwrap())
        .join("bin/rust-lld");
    for name in ["hello", "ticks", "fault", "note", "desktop"] {
        let ext = if name == "desktop" { "c" } else { "S" };
        let obj = out.join(format!("{name}.o"));
        assert!(Command::new("clang")
            .args([
                "--target=x86_64-none-elf",
                "-ffreestanding",
                "-fno-stack-protector",
                "-mno-red-zone",
                "-mgeneral-regs-only",
                "-mcmodel=large",
                "-Os",
                "-c"
            ])
            .arg(format!("apps/{name}.{ext}"))
            .arg("-o")
            .arg(&obj)
            .status()
            .expect("install clang to assemble user applications")
            .success());
        assert!(Command::new(&linker)
            .args(["-flavor", "gnu", "-T", "apps/user.ld"])
            .arg(obj)
            .arg("-o")
            .arg(out.join(name))
            .status()
            .unwrap()
            .success());
    }
}
