// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS Vulkan loader CLI

use std::path::PathBuf;
use std::process::exit;
use vulkan_loader::{Extension, Layer, LayerType, Loader, LoaderType, VulkanLoader};

fn state_path() -> PathBuf {
    VulkanLoader::state_path()
}

fn load() -> VulkanLoader {
    let path = state_path();
    if path.exists() {
        if let Ok(m) = VulkanLoader::load_from(&path) {
            return m;
        }
    }
    VulkanLoader::new()
}

fn save(m: &VulkanLoader) -> Result<(), String> {
    m.save_to(&state_path())
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-vulkan-loader <command> [args]");
    eprintln!("commands:");
    eprintln!("  add-loader <id> <name> <type> <path> <version>");
    eprintln!("  remove-loader <id>");
    eprintln!("  list-loaders");
    eprintln!("  add-layer <id> <name> <type> <path>");
    eprintln!("  remove-layer <id>");
    eprintln!("  list-layers");
    eprintln!("  add-instance-ext <name> <version> [required]");
    eprintln!("  add-device-ext <name> <version> [required]");
    eprintln!("  list-instance-exts");
    eprintln!("  list-device-exts");
    eprintln!("  path");
    exit(2);
}

fn parse_loader_type(s: &str) -> LoaderType {
    match s.to_lowercase().as_str() {
        "system" => LoaderType::System,
        "mesa" => LoaderType::Mesa,
        "nvidia" => LoaderType::Nvidia,
        "amd" => LoaderType::AMD,
        "intel" => LoaderType::Intel,
        "custom" => LoaderType::Custom,
        _ => LoaderType::System,
    }
}

fn parse_layer_type(s: &str) -> LayerType {
    match s.to_lowercase().as_str() {
        "validation" => LayerType::Validation,
        "synchronization" => LayerType::Synchronization,
        "renderdoc" => LayerType::RenderDoc,
        "custom" => LayerType::Custom,
        _ => LayerType::Custom,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let mut mgr = load();
    let result: Result<(), String> = (|| {
        match args[0].as_str() {
            "add-loader" => {
                if args.len() != 6 {
                    return Err("usage: sigmaos-vulkan-loader add-loader <id> <name> <type> <path> <version>".into());
                }
                let l = Loader {
                    id: args[1].clone(),
                    name: args[2].clone(),
                    kind: parse_loader_type(&args[3]),
                    library_path: PathBuf::from(&args[4]),
                    version: args[5].clone(),
                    enabled: true,
                };
                mgr.add_loader(l).map_err(|e| e.to_string())?;
                save(&mgr)?;
                println!("added loader '{}'", args[1]);
            }
            "remove-loader" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-vulkan-loader remove-loader <id>".into());
                }
                mgr.remove_loader(&args[1]).map_err(|e| e.to_string())?;
                save(&mgr)?;
                println!("removed loader '{}'", args[1]);
            }
            "list-loaders" => {
                for l in mgr.list_loaders() {
                    println!(
                        "{} — {} ({:?}) — {} — {}",
                        l.id,
                        l.name,
                        l.kind,
                        l.library_path.display(),
                        l.version
                    );
                }
                println!("count: {}", mgr.loader_count());
            }
            "add-layer" => {
                if args.len() != 5 {
                    return Err(
                        "usage: sigmaos-vulkan-loader add-layer <id> <name> <type> <path>".into(),
                    );
                }
                let layer = Layer {
                    id: args[1].clone(),
                    name: args[2].clone(),
                    kind: parse_layer_type(&args[3]),
                    library_path: PathBuf::from(&args[4]),
                    enabled: true,
                };
                mgr.add_layer(layer).map_err(|e| e.to_string())?;
                save(&mgr)?;
                println!("added layer '{}'", args[1]);
            }
            "remove-layer" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-vulkan-loader remove-layer <id>".into());
                }
                mgr.remove_layer(&args[1]).map_err(|e| e.to_string())?;
                save(&mgr)?;
                println!("removed layer '{}'", args[1]);
            }
            "list-layers" => {
                for l in mgr.list_layers() {
                    println!(
                        "{} — {} ({:?}) — {}",
                        l.id,
                        l.name,
                        l.kind,
                        l.library_path.display()
                    );
                }
                println!("count: {}", mgr.layer_count());
            }
            "add-instance-ext" => {
                if args.len() < 4 {
                    return Err(
                        "usage: sigmaos-vulkan-loader add-instance-ext <name> <version> [required]"
                            .into(),
                    );
                }
                let version: u32 = args[3].parse().map_err(|_| "invalid version".to_string())?;
                let required = args.get(4).map(|s| s == "true").unwrap_or(false);
                mgr.add_instance_extension(Extension {
                    name: args[2].clone(),
                    version,
                    required,
                });
                save(&mgr)?;
                println!("added instance extension '{}'", args[2]);
            }
            "add-device-ext" => {
                if args.len() < 4 {
                    return Err(
                        "usage: sigmaos-vulkan-loader add-device-ext <name> <version> [required]"
                            .into(),
                    );
                }
                let version: u32 = args[3].parse().map_err(|_| "invalid version".to_string())?;
                let required = args.get(4).map(|s| s == "true").unwrap_or(false);
                mgr.add_device_extension(Extension {
                    name: args[2].clone(),
                    version,
                    required,
                });
                save(&mgr)?;
                println!("added device extension '{}'", args[2]);
            }
            "list-instance-exts" => {
                for ext in mgr.list_instance_extensions() {
                    println!(
                        "{} — v{} {}",
                        ext.name,
                        ext.version,
                        if ext.required { "(required)" } else { "" }
                    );
                }
            }
            "list-device-exts" => {
                for ext in mgr.list_device_extensions() {
                    println!(
                        "{} — v{} {}",
                        ext.name,
                        ext.version,
                        if ext.required { "(required)" } else { "" }
                    );
                }
            }
            "path" => {
                println!("{}", state_path().display());
            }
            other => return Err(format!("unknown command: {other}")),
        }
        Ok(())
    })();
    match result {
        Ok(()) => {}
        Err(e) => {
            eprintln!("sigmaos-vulkan-loader: {e}");
            if e.starts_with("unknown command") {
                usage();
            }
            exit(1);
        }
    }
}
