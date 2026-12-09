//! Vulkan loader ICD/layer manifest model.
//!
//! Parses ICD manifests (`icd.d/*.json`, `VK_ICD_FILENAMES`) and
//! implicit/explicit layer manifests (`vk_layer_*.json`), resolves
//! library paths, and merges search-path env vars per the loader spec.

use crate::json::parse as parse_json;
use std::path::{Path, PathBuf};

/// A Vulkan ICD (Installable Client Driver) manifest entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Icd {
    /// `api_version` string, e.g. "1.3.0".
    pub api_version: String,
    /// Path to the driver library (resolved against manifest dir).
    pub library_path: PathBuf,
    /// `library_arch` if specified.
    pub library_arch: Option<String>,
    /// `is_portability_driver` flag.
    pub is_portability_driver: bool,
}

/// A Vulkan layer manifest entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    /// "instance" | "implicit_layer".
    pub kind: String,
    pub library_path: PathBuf,
    pub api_version: Option<String>,
    pub implementation_version: Option<String>,
    pub description: Option<String>,
    /// `functions` map exported by the layer (name -> "disable_"|"enable_").
    pub functions: Vec<String>,
    /// `disable_environment` overrides.
    pub disable_env: Vec<String>,
}

/// Parse an ICD manifest JSON file. Returns None if not an ICD doc.
pub fn parse_icd(text: &str, manifest_dir: &Path) -> Option<Icd> {
    let j = parse_json(text).ok()?;
    let icd = j.get("ICD")?;
    let lib = icd.get("library_path")?.as_str()?;
    let library_path = resolve_lib(manifest_dir, lib);
    Some(Icd {
        api_version: icd
            .get("api_version")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        library_path,
        library_arch: icd
            .get("library_arch")
            .and_then(|v| v.as_str())
            .map(String::from),
        is_portability_driver: icd
            .get("is_portability_driver")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    })
}

/// Parse a layer manifest JSON (explicit or implicit layer doc).
/// Handles both `{"file_format_version":..., "layer": {...}}` and
/// `{"layer": {...}}` shapes, plus implicit_layer docs.
pub fn parse_layer(text: &str, manifest_dir: &Path) -> Option<Layer> {
    let j = parse_json(text).ok()?;
    let layer = j.get("layer").or_else(|| j.get("implicit_layer"))?;
    let name = layer.get("name")?.as_str()?.to_string();
    let lib = layer.get("library_path")?.as_str()?;
    let functions = layer
        .get("functions")
        .and_then(|f| f.as_object())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let disable_env = layer
        .get("disable_environment")
        .and_then(|d| d.as_object())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    Some(Layer {
        name,
        kind: if j.get("implicit_layer").is_some() {
            "implicit_layer"
        } else {
            "instance"
        }
        .to_string(),
        library_path: resolve_lib(manifest_dir, lib),
        api_version: layer
            .get("api_version")
            .and_then(|v| v.as_str())
            .map(String::from),
        implementation_version: layer
            .get("implementation_version")
            .and_then(|v| v.as_str())
            .map(String::from),
        description: layer
            .get("description")
            .and_then(|v| v.as_str())
            .map(String::from),
        functions,
        disable_env,
    })
}

fn resolve_lib(dir: &Path, lib: &str) -> PathBuf {
    let p = Path::new(lib);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        dir.join(p)
    }
}

/// Search-path env vars the Vulkan loader honors (in precedence order).
pub const LAYER_PATH_ENV: &str = "VK_LAYER_PATH";
pub const IMPLICIT_PATH_ENV: &str = "VK_IMPLICIT_LAYER_PATH";
pub const ICD_FILENAMES_ENV: &str = "VK_ICD_FILENAMES";
pub const LAYER_FILENAMES_ENV: &str = "VK_LAYER_FILENAMES";
pub const DRIVER_FILES_ENV: &str = "VK_DRIVER_FILES";

/// Split a loader path-list env var (colon-separated on Unix).
pub fn split_path_list(v: &str) -> Vec<PathBuf> {
    v.split(':')
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Merge search dirs: env-specified dirs take precedence over the
/// built-in dirs, deduplicated preserving order.
pub fn merge_search_paths(env: &[PathBuf], builtin: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in env.iter().chain(builtin.iter()) {
        if !out.contains(p) {
            out.push(p.clone());
        }
    }
    out
}

/// Discover ICD manifests under `dir` (non-recursive, *.json).
pub fn discover_icd(dir: &Path) -> Vec<(PathBuf, Option<Icd>)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let icd = std::fs::read_to_string(&p)
                .ok()
                .and_then(|t| parse_icd(&t, p.parent().unwrap_or(dir)));
            out.push((p, icd));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Discover layer manifests under `dir`.
pub fn discover_layers(dir: &Path) -> Vec<(PathBuf, Option<Layer>)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let layer = std::fs::read_to_string(&p)
                .ok()
                .and_then(|t| parse_layer(&t, p.parent().unwrap_or(dir)));
            out.push((p, layer));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICD_JSON: &str = r#"{
        "file_format_version": "1.0.0",
        "ICD": {
            "api_version": "1.3.0",
            "library_path": "libvulkan_lvp.so",
            "library_arch": "64",
            "is_portability_driver": true
        }
    }"#;

    const LAYER_JSON: &str = r#"{
        "file_format_version": "1.0.0",
        "layer": {
            "name": "VK_LAYER_KHRONOS_validation",
            "type": "GLOBAL",
            "library_path": "libVkLayer_khronos_validation.so",
            "api_version": "1.3.0",
            "implementation_version": "1.2.0",
            "description": "Khronos Validation Layer",
            "functions": { "vkCreateDevice": "enable_", "vkDestroyDevice": "enable_" },
            "disable_environment": { "DISABLE_LAYER_KHRONOS_validation": "1" }
        }
    }"#;

    #[test]
    fn parses_icd_manifest() {
        let d = Path::new("/usr/share/vulkan/icd.d");
        let icd = parse_icd(ICD_JSON, d).unwrap();
        assert_eq!(icd.api_version, "1.3.0");
        assert_eq!(icd.library_path, d.join("libvulkan_lvp.so"));
        assert_eq!(icd.library_arch.as_deref(), Some("64"));
        assert!(icd.is_portability_driver);
        // absolute path stays absolute
        let abs = parse_icd(r#"{"ICD":{"library_path":"/opt/lib/libvk.so"}}"#, d).unwrap();
        assert_eq!(abs.library_path, PathBuf::from("/opt/lib/libvk.so"));
    }

    #[test]
    fn parses_layer_manifest() {
        let d = Path::new("/usr/share/vulkan/explicit_layer.d");
        let l = parse_layer(LAYER_JSON, d).unwrap();
        assert_eq!(l.name, "VK_LAYER_KHRONOS_validation");
        assert_eq!(l.kind, "instance");
        assert_eq!(l.library_path, d.join("libVkLayer_khronos_validation.so"));
        assert_eq!(l.functions.len(), 2);
        assert!(l
            .disable_env
            .contains(&"DISABLE_LAYER_KHRONOS_validation".to_string()));
    }

    #[test]
    fn implicit_layer_kind() {
        let j = r#"{"implicit_layer": {"name":"X","library_path":"libx.so"}}"#;
        let l = parse_layer(j, Path::new("/d")).unwrap();
        assert_eq!(l.kind, "implicit_layer");
    }

    #[test]
    fn rejects_non_manifest() {
        assert!(parse_icd("{}", Path::new("/d")).is_none());
        assert!(parse_icd("not json", Path::new("/d")).is_none());
        assert!(parse_layer("{\"foo\":1}", Path::new("/d")).is_none());
    }

    #[test]
    fn search_path_merge() {
        let env = vec![PathBuf::from("/custom")];
        let builtin = vec![
            PathBuf::from("/usr/share/vulkan/implicit_layer.d"),
            PathBuf::from("/custom"),
        ];
        let merged = merge_search_paths(&env, &builtin);
        assert_eq!(merged[0], PathBuf::from("/custom"));
        assert_eq!(merged.len(), 2); // dedup
    }

    #[test]
    fn path_list_split() {
        assert_eq!(
            split_path_list("/a:/b::/c"),
            vec![
                PathBuf::from("/a"),
                PathBuf::from("/b"),
                PathBuf::from("/c")
            ]
        );
    }
}
