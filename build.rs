// Embeds the UI, and for Windows also the icon, version resource and installer page.
#[path = "src/logo.rs"]
mod logo;
#[path = "tools/ui.rs"]
mod ui;
use flate2::{Compression, write::GzEncoder};
use std::{env, fs, io::Write, path::PathBuf, process::Command};

fn build_ui(dir: &std::path::Path) {
    for path in [
        "tools/ui.rs",
        "package.json",
        "pnpm-lock.yaml",
        "tsconfig.json",
        "ui/index.html",
        "src/model/virtual-keys.txt",
        "ui/installer/index.ts",
        "ui/installer/phrases.ts",
        "ui/installer/types.d.ts",
        "ui/osc-guide.svg",
        "ui/vrchat.png",
        "ui/style.css",
        "ui/types.d.ts",
        "ui/preview.ts",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    for name in ui::SCRIPTS {
        println!("cargo:rerun-if-changed=ui/{name}.ts");
    }
    let mut pnpm = if cfg!(windows) {
        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/C", "pnpm"]);
        cmd
    } else {
        Command::new("pnpm")
    };
    let status = pnpm
        .args(["exec", "tsc", "-p", "tsconfig.json"])
        .status()
        .expect("Run mise install");
    assert!(
        status.success(),
        "UI build failed. Run mise run setup and mise run build:ui"
    );
    let css = fs::read_to_string("ui/style.css").unwrap();
    let page = ui::page().unwrap().replace("/*STYLES*/", &css);
    let mut compressed = GzEncoder::new(Vec::new(), Compression::best());
    compressed.write_all(page.as_bytes()).unwrap();
    fs::write(dir.join("vrcq.html.gz"), compressed.finish().unwrap()).unwrap();
}

fn main() {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    build_ui(&dir);
    println!("cargo:rerun-if-changed=src/logo.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if env::var("TARGET").as_deref() != Ok("x86_64-pc-windows-msvc") {
        return;
    }
    println!("cargo:rerun-if-changed=ui/installer/index.html");
    println!("cargo:rerun-if-env-changed=VRCQ_INSTALLER_LICENSES");
    let licenses = env::var("VRCQ_INSTALLER_LICENSES")
        .map(|path| {
            println!("cargo:rerun-if-changed={path}");
            fs::read_to_string(path).unwrap()
        })
        .unwrap_or_default();
    let installer = ui::installer().unwrap().replace("/*LICENSES*/", &licenses);
    fs::write(dir.join("installer.html"), installer).unwrap();

    let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for n in [
        40u32 + 64 * 64 * 4 + 512,
        22,
        40,
        64,
        128,
        0x200001,
        0,
        64 * 64 * 4,
        0,
        0,
        0,
        0,
    ] {
        ico.extend(n.to_le_bytes());
    }
    let pixels = logo::pixels();
    for row in pixels.chunks_exact(256).rev() {
        for p in row.chunks_exact(4) {
            ico.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    ico.extend([0; 512]);
    fs::write(dir.join("app.ico"), ico).unwrap();
    // tools/msix.py stores these as the package's PNG assets.
    for size in [44, 50, 150] {
        fs::write(dir.join(format!("logo-{size}.rgba")), logo::render(size)).unwrap();
    }
    let version = env!("CARGO_PKG_VERSION");
    let quad = version.replace('.', ",") + ",0";
    for (bin, description, filename) in [
        ("vrcq", "VRCQ", "VRCQ.exe"),
        ("vrcq-installer", "VRCQ Setup", "VRCQ-Installer.exe"),
    ] {
        let rc = format!(
            r#"1 ICON "app.ico"
1 VERSIONINFO
FILEVERSION {quad}
PRODUCTVERSION {quad}
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "{description}"
   VALUE "FileVersion", "{version}"
   VALUE "OriginalFilename", "{filename}"
   VALUE "ProductName", "VRCQ"
   VALUE "ProductVersion", "{version}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END"#
        );
        let input = format!("{bin}.rc");
        let output = format!("{bin}.res");
        fs::write(dir.join(&input), rc).unwrap();
        let compiler = if cfg!(windows) { "rc.exe" } else { "llvm-rc" };
        let status = Command::new(compiler)
            .current_dir(&dir)
            .args(["/fo", &output, &input])
            .status()
            .expect("Install Windows SDK rc or llvm-rc");
        assert!(status.success());
        println!(
            "cargo:rustc-link-arg-bin={bin}={}",
            dir.join(output).display()
        );
    }
}
