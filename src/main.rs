#![forbid(unsafe_code)]
//! sigmaos-vulkan-loader — Vulkan ICD/loader diagnostics for SigmaOS.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{exit, Command};

fn which(prog: &str) -> Option<PathBuf> {
    for dir in env::split_paths(&env::var_os("PATH")?) {
        let cand = dir.join(prog);
        if cand.is_file() { return Some(cand); }
    }
    None
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-vulkan-loader <command>");
    eprintln!("commands:");
    eprintln!("  info      run vulkaninfo --summary");
    eprintln!("  icd       list installed Vulkan ICDs");
    eprintln!("  status    loader + ICD status");
    exit(2);
}

fn icd_dirs() -> Vec<PathBuf> {
    [
        "/usr/share/vulkan/icd.d",
        "/etc/vulkan/icd.d",
        "/usr/local/share/vulkan/icd.d",
    ]
    .iter()
    .map(PathBuf::from)
    .filter(|d| d.is_dir())
    .collect()
}

fn list_icds() -> usize {
    let mut n = 0;
    for d in icd_dirs() {
        if let Ok(rd) = fs::read_dir(&d) {
            for e in rd.flatten() {
                if e.path().extension().map(|x| x == "json").unwrap_or(false) {
                    println!("  {}", e.path().display());
                    n += 1;
                }
            }
        }
    }
    n
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() { usage(); }
    let code = match args[0].as_str() {
        "info" => match which("vulkaninfo") {
            Some(p) => match Command::new(&p).args(["--summary"]).status() {
                Ok(s) => s.code().unwrap_or(1),
                Err(e) => { eprintln!("sigmaos-vulkan-loader: {e}"); 1 }
            },
            None => { eprintln!("sigmaos-vulkan-loader: vulkaninfo not found"); 1 }
        },
        "icd" => {
            if list_icds() == 0 { println!("no ICDs found"); }
            0
        }
        "status" => {
            println!("vulkaninfo: {}", if which("vulkaninfo").is_some() { "found" } else { "missing" });
            let n = list_icds();
            println!("ICDs: {n}");
            if n == 0 { 1 } else { 0 }
        }
        other => { eprintln!("sigmaos-vulkan-loader: unknown command: {other}"); usage(); }
    };
    exit(code);
}
