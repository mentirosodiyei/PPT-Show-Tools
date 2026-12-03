// No console window when opened from Explorer; the CLI reattaches to the parent's.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gui;
mod images;
mod media;
mod merge;
mod office;
mod package;
mod padding;
mod pdf;
mod powerpoint;
mod reports;
mod scaler;
mod settings;
mod textfit;
mod tools;
mod updater;
mod verifier;
mod video;
mod xml;

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum Error {
    Fail(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Fail(s) => f.write_str(s),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;
pub fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Fail(message.into()))
}

/// Pretty JSON with sorted keys, like the macOS reports.
pub fn to_json<T: serde::Serialize>(value: &T) -> Result<Vec<u8>> {
    let v = serde_json::to_value(value).or_else(|e| fail(e.to_string()))?;
    serde_json::to_vec_pretty(&v).or_else(|e| fail(e.to_string()))
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<()> {
    println!("{}", String::from_utf8_lossy(&to_json(value)?));
    Ok(())
}

#[cfg(windows)]
fn attach_console() {
    extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    unsafe {
        AttachConsole(u32::MAX);
    }
}

fn run_cli(all: &[String]) -> i32 {
    let mut args: Vec<&String> = vec![];
    let mut size: Option<&String> = None;
    let (mut layout, mut transition, mut advance, mut background) = ("one".to_string(), "none".to_string(), None::<String>, "000000".to_string());
    let (mut kinds, mut slides, mut order) = ("images,audio,video".to_string(), "all".to_string(), "shown".to_string());
    let mut i = 0;
    while i < all.len() {
        // --fit-non169 is accepted for compatibility: every size is now adapted.
        if all[i] == "--fit-non169" {
            i += 1;
            continue;
        }
        if all[i] == "--size" && i + 1 < all.len() {
            size = Some(&all[i + 1]);
            i += 2;
            continue;
        }
        if ["--layout", "--transition", "--advance", "--background", "--kinds", "--slides", "--order"].contains(&all[i].as_str()) && i + 1 < all.len() {
            match all[i].as_str() {
                "--kinds" => kinds = all[i + 1].clone(),
                "--slides" => slides = all[i + 1].clone(),
                "--order" => order = all[i + 1].clone(),
                "--layout" => layout = all[i + 1].clone(),
                "--background" => background = all[i + 1].trim_start_matches('#').to_string(),
                "--transition" => transition = all[i + 1].clone(),
                _ => advance = Some(all[i + 1].clone()),
            }
            i += 2;
            continue;
        }
        args.push(&all[i]);
        i += 1;
    }
    let paths = |from: usize| -> Vec<PathBuf> { args[from..].iter().map(PathBuf::from).collect() };
    let command = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let result: Result<i32> = (|| {
        // --size WIDTHxHEIGHT in pixels, or "auto".
        let fixed = match size.map(|s| s.as_str()) {
            None | Some("auto") => None,
            Some(s) => {
                let parts: Vec<i64> = s.to_lowercase().split('x').filter_map(|p| p.parse().ok()).collect();
                if parts.len() != 2 {
                    return fail("--size must be WIDTHxHEIGHT in pixels, for example 4800x1344, or auto.");
                }
                Some(settings::fixed_from_pixels(parts[0], parts[1])?)
            }
        };
        match command {
            "--office-prepare" if args.len() >= 4 => {
                print_json(&office::prepare(&paths(3), &PathBuf::from(args[2]), fixed)?)?;
                Ok(0)
            }
            "--office-verify" if args.len() >= 4 => {
                let checks = office::verify(&paths(3), &PathBuf::from(args[2]))?;
                print_json(&checks)?;
                Ok(if checks.iter().all(|c| c.issues.is_empty()) { 0 } else { 2 })
            }
            "--verify" if args.len() >= 5 => {
                let checks = verifier::inspect(&paths(3), &PathBuf::from(args[2]), fixed)?;
                print_json(&checks)?;
                Ok(if checks.iter().all(|c| c.issues.is_empty()) { 0 } else { 2 })
            }
            "--check-update" if args.len() == 2 => {
                let release = updater::latest()?;
                let latest = release.as_ref().map(|r| r.version_text()).unwrap_or_else(updater::current_version);
                let asset = release.as_ref().map(updater::asset_name).unwrap_or_default();
                println!("{}", serde_json::json!({"current": updater::current_version(), "latest": latest, "newer": release.is_some(), "asset": asset}));
                Ok(0)
            }
            "--download-update" if args.len() == 2 => {
                let Some(release) = updater::latest()? else { return fail("There is no newer version.") };
                println!("{}", updater::download(&release, &|_| {})?.display());
                Ok(0)
            }
            "--install-update" if args.len() == 4 => {
                #[cfg(windows)]
                updater::install_portable(&PathBuf::from(args[2]), &PathBuf::from(args[3]))?;
                #[cfg(not(windows))]
                if args[2].ends_with(".zip") {
                    updater::install_portable(&PathBuf::from(args[2]), &PathBuf::from(args[3]))?;
                } else {
                    updater::install_portable_tar(&PathBuf::from(args[2]), &PathBuf::from(args[3]))?;
                }
                println!("Installed");
                Ok(0)
            }
            "--extract-media" if args.len() == 4 => {
                let mut chosen = vec![];
                for k in kinds.to_lowercase().split(',') {
                    match media::MediaKind::parse(k.trim()) {
                        Some(kind) => chosen.push(kind),
                        None => return fail("--kinds takes images, audio and/or video, separated by commas."),
                    }
                }
                let destination = PathBuf::from(args[2]);
                match media::extract_media(&PathBuf::from(args[3]), &destination, &chosen, &slides) {
                    Ok(r) => {
                        print_json(&r)?;
                        Ok(0)
                    }
                    Err(e) => {
                        let log = reports::log_failure(&destination.join("media"), &e.to_string());
                        eprintln!("{e}\nLog: {log}");
                        Ok(1)
                    }
                }
            }
            "--images-to-ppt" if args.len() >= 4 => {
                let Some(chosen) = images::ImageLayout::parse(&layout) else { return fail("--layout must be one, four or random.") };
                if order != "shown" && order != "random" {
                    return fail("--order must be shown or random.");
                }
                let seconds = match &advance {
                    Some(a) => Some(a.parse::<f64>().or_else(|_| fail("--advance takes seconds, for example 5."))?),
                    None => None,
                };
                let output = PathBuf::from(args[2]);
                match images::images_to_ppt(&paths(3), &output, fixed, chosen, &transition, seconds, &background, order == "random") {
                    Ok(r) => {
                        print_json(&r)?;
                        Ok(0)
                    }
                    Err(e) => {
                        let log = reports::log_failure(&output, &e.to_string());
                        eprintln!("{e}\nLog: {log}");
                        Ok(1)
                    }
                }
            }
            "--pdf-to-ppt" | "--resize" | "--to-169" | "--extract-notes" if args.len() == 4 => {
                let (input, output) = (PathBuf::from(args[3]), PathBuf::from(args[2]));
                let report = match command {
                    "--pdf-to-ppt" => tools::pdf_to_ppt(&input, &output, fixed),
                    "--extract-notes" => tools::extract_notes(&input, &output),
                    "--to-169" => tools::resize(&input, &output, None),
                    _ => tools::resize(&input, &output, fixed),
                };
                match report {
                    Ok(r) => {
                        print_json(&r)?;
                        Ok(0)
                    }
                    Err(e) => {
                        let log = reports::log_failure(&output, &e.to_string());
                        eprintln!("{e}\nLog: {log}");
                        Ok(1)
                    }
                }
            }
            "--merge-powerpoint" if args.len() >= 5 => {
                let report = powerpoint::merge(&paths(3), &PathBuf::from(args[2]), fixed, &|m| eprintln!("{m}"))?;
                println!("{} slides saved by PowerPoint. Report: {}", report.power_point_slides, report_path(args[2]));
                Ok(if report.passed() { 0 } else { 2 })
            }
            "--merge" if args.len() >= 5 => {
                let report = merge::merge(&paths(3), &PathBuf::from(args[2]), fixed)?;
                println!("{} slides. Report: {}", report.total_slides, report_path(args[2]));
                Ok(if report.structural_validation_passed() { 0 } else { 2 })
            }
            _ => fail("Usage: PPTShowTools --merge [--size WxH] output.pptx input1.pptx input2.pptx […]\n       PPTShowTools --merge-powerpoint [--size WxH] output.pptx input1.pptx input2.pptx […]\n       PPTShowTools --resize [--size WxH] output.pptx input.pptx\n       PPTShowTools --pdf-to-ppt [--size WxH] output.pptx input.pdf\n       PPTShowTools --extract-notes output.pptx input.pptx\n       PPTShowTools --extract-media [--kinds images,audio,video] [--slides all|1-3,5] destination-folder input.pptx\n       PPTShowTools --images-to-ppt [--size WxH] [--layout one|four|random] [--transition none|fade|push|wipe|split|cover|dissolve|zoom|random] [--advance SECONDS] [--background RRGGBB] [--order shown|random] output.pptx image-or-folder […]"),
        }
    })();
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn report_path(output: &str) -> String {
    reports::file(std::path::Path::new(output), ".report.json").map(|p| p.display().to_string()).unwrap_or_else(|| "none".into())
}

/// Programs are started from the Windows folders by full path: started by name,
/// Windows would look in the app's own folder first (for example Downloads,
/// next to the portable app), where a file of the same name could be planted.
#[cfg(windows)]
pub fn system_program(name: &str) -> std::path::PathBuf {
    let mut buffer = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    std::path::PathBuf::from(String::from_utf16_lossy(&buffer[..n.min(buffer.len())])).join(name)
}
#[cfg(windows)]
pub fn windows_program(name: &str) -> std::path::PathBuf {
    let mut buffer = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetWindowsDirectoryW(Some(&mut buffer)) } as usize;
    std::path::PathBuf::from(String::from_utf16_lossy(&buffer[..n.min(buffer.len())])).join(name)
}

fn main() {
    // DLLs load only from System32, never from the app's folder or the current one.
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
    updater::app_path();
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        #[cfg(windows)]
        attach_console();
        std::process::exit(run_cli(&args));
    }
    if let Err(e) = gui::run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
