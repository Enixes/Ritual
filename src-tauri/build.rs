use std::{env, path::PathBuf, process::Command};

fn xcrun(args: &[&str]) -> PathBuf {
    let output = Command::new("xcrun").args(args).output().unwrap();
    assert!(output.status.success(), "Install the macOS developer tools");
    String::from_utf8(output.stdout).unwrap().trim().into()
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            _ => panic!("Unsupported Mac architecture"),
        };
        let swift = xcrun(&["--find", "swiftc"]);
        let sdk = xcrun(&["--sdk", "macosx", "--show-sdk-path"]);
        println!("cargo:rerun-if-changed=src/mac/Voice.swift");
        println!("cargo:rerun-if-changed=src/mac/Listening.swift");
        println!("cargo:rerun-if-changed=Info.plist");
        println!("cargo:rerun-if-changed=Entitlements.plist");
        let status = Command::new(&swift)
            .args([
                "-parse-as-library",
                "-swift-version",
                "5",
                "-target",
                &format!("{arch}-apple-macosx11.0"),
                "-sdk",
            ])
            .arg(&sdk)
            .args([
                "-emit-library",
                "-static",
                "-O",
                "-module-name",
                "RitualVoice",
                "-module-cache-path",
            ])
            .arg(out.join("swift-cache"))
            .args(["src/mac/Voice.swift", "src/mac/Listening.swift", "-o"])
            .arg(out.join("libRitualVoice.a"))
            .status()
            .unwrap();
        assert!(
            status.success(),
            "Could not compile Ritual's Mac voice bridge"
        );
        for dir in [
            out,
            swift
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("lib/swift/macosx"),
            sdk.join("usr/lib/swift"),
        ] {
            println!("cargo:rustc-link-search=native={}", dir.display());
        }
        println!("cargo:rustc-link-lib=static=RitualVoice");
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    tauri_build::build()
}
