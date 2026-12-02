//! Сборка и упаковка компоненты: `cargo xtask <команда> [цели...]`

use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const CRATE_NAME: &str = "jsonschema_1c";
const OUT_DIR: &str = "out";

#[derive(Clone, Copy)]
enum Os {
    Windows,
    Linux,
}

/// Цель сборки: короткое имя, ОС и разрядность, имя файла в пакете берётся из `Manifest.xml`
struct Target {
    name: &'static str,
    os: Os,
    x64: bool,
}

const TARGETS: &[Target] = &[
    Target { name: "win32", os: Os::Windows, x64: false },
    Target { name: "win64", os: Os::Windows, x64: true },
    Target { name: "linux32", os: Os::Linux, x64: false },
    Target { name: "linux64", os: Os::Linux, x64: true },
];

impl Target {
    /// Windows на Windows собирается cargo (msvc), в остальных случаях - cross (gnu)
    fn use_cross(&self) -> bool {
        !matches!(self.os, Os::Windows) || !cfg!(windows)
    }

    fn triple(&self) -> &'static str {
        match (self.os, self.x64, self.use_cross()) {
            (Os::Windows, false, false) => "i686-pc-windows-msvc",
            (Os::Windows, true, false) => "x86_64-pc-windows-msvc",
            (Os::Windows, false, true) => "i686-pc-windows-gnu",
            (Os::Windows, true, true) => "x86_64-pc-windows-gnu",
            (Os::Linux, false, _) => "i686-unknown-linux-gnu",
            (Os::Linux, true, _) => "x86_64-unknown-linux-gnu",
        }
    }

    /// Путь к собранной библиотеке относительно `target`
    fn artifact(&self) -> String {
        let file = match self.os {
            Os::Windows => format!("{CRATE_NAME}.dll"),
            Os::Linux => format!("lib{CRATE_NAME}.so"),
        };
        format!("{}/release/{file}", self.triple())
    }

    /// Имя файла в пакете
    fn package_name(&self) -> String {
        let bits = if self.x64 { "x64" } else { "x32" };
        let ext = match self.os {
            Os::Windows => "dll",
            Os::Linux => "so",
        };
        format!("{CRATE_NAME}_{bits}.{ext}")
    }
}

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ошибка: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result {
    let mut args = env::args().skip(1);
    let command = args.next();
    let names: Vec<String> = args.collect();

    match command.as_deref() {
        Some("build") => build(&select_targets(&names)?),
        Some("pack") => {
            let targets = select_targets(&names)?;
            build(&targets)?;
            pack(&targets)
        }
        _ => {
            print_help();
            Ok(())
        }
    }
}

fn print_help() {
    let names: Vec<_> = TARGETS.iter().map(|t| t.name).collect();
    println!(
        "Использование: cargo xtask <команда> [цели...]

Команды:
  build   собрать release-версии компоненты
  pack    собрать и упаковать в {OUT_DIR}/{CRATE_NAME}.zip вместе с Manifest.xml

Цели: {} (по умолчанию все)
Windows на Windows собирается cargo (msvc), остальное - cross (нужен Docker).",
        names.join(", ")
    );
}

fn select_targets(names: &[String]) -> Result<Vec<&'static Target>> {
    if names.is_empty() {
        return Ok(TARGETS.iter().collect());
    }
    names
        .iter()
        .map(|name| {
            TARGETS
                .iter()
                .find(|t| t.name == name)
                .ok_or_else(|| format!("неизвестная цель '{name}'").into())
        })
        .collect()
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask лежит в корне проекта")
        .to_path_buf()
}

fn build(targets: &[&Target]) -> Result {
    let root = project_root();
    for target in targets {
        let program = if target.use_cross() {
            "cross".to_string()
        } else {
            env::var("CARGO").unwrap_or_else(|_| "cargo".to_string())
        };
        println!("== {}: {program} build --target {}", target.name, target.triple());

        let mut command = Command::new(&program);
        command
            .current_dir(&root)
            .args(["build", "--release", "--package", CRATE_NAME, "--target"])
            .arg(target.triple());
        if target.use_cross() {
            // Обёртка rustc хоста (например sccache.exe из ~/.cargo/config.toml)
            // недоступна в контейнере cross: пустое значение отключает её.
            // Переменная передаётся в контейнер через passthrough в Cross.toml;
            // аргумент --config не подходит: кавычки может съесть оболочка в контейнере
            command.env("CARGO_BUILD_RUSTC_WRAPPER", "");
        }
        let status = command
            .status()
            .map_err(|e| format!("не удалось запустить {program}: {e}"))?;
        if !status.success() {
            return Err(format!("сборка {} завершилась с ошибкой", target.name).into());
        }
    }
    Ok(())
}

fn pack(targets: &[&Target]) -> Result {
    let root = project_root();
    let out = root.join(OUT_DIR);
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    fs::create_dir_all(&out)?;
    fs::copy(root.join("Manifest.xml"), out.join("Manifest.xml"))?;

    let mut files = vec![(root.join("Manifest.xml"), "Manifest.xml".to_string())];
    for target in targets {
        let src = root.join("target").join(target.artifact());
        let name = target.package_name();
        fs::copy(&src, out.join(&name))
            .map_err(|e| format!("не удалось скопировать {}: {e}", src.display()))?;
        files.push((src, name));
    }

    let zip_path = out.join(format!("{CRATE_NAME}.zip"));
    let mut zip = ZipWriter::new(File::create(&zip_path)?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (path, name) in &files {
        zip.start_file(name.as_str(), options)?;
        io::copy(&mut File::open(path)?, &mut zip)?;
    }
    zip.finish()?;

    println!("== готово: {}", zip_path.display());
    Ok(())
}
