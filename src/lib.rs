// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-vulkan-loader: Vulkan loader component model.
//!
//! Vulkan loader management with driver layers, validation layers,
//! instance extensions, device extensions, and JSON persistence.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoaderType {
    System,
    Mesa,
    Nvidia,
    AMD,
    Intel,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LayerType {
    Validation,
    Synchronization,
    RenderDoc,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Loader {
    pub id: String,
    pub name: String,
    pub kind: LoaderType,
    pub library_path: PathBuf,
    pub version: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Layer {
    pub id: String,
    pub name: String,
    pub kind: LayerType,
    pub library_path: PathBuf,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Extension {
    pub name: String,
    pub version: u32,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VulkanLoaderError {
    EmptyLoaderName,
    EmptyLibraryPath,
    DuplicateLoader(String),
    LoaderNotFound(String),
    EmptyLayerName,
    DuplicateLayer(String),
    LayerNotFound(String),
}

impl fmt::Display for VulkanLoaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLoaderName => write!(f, "loader name must not be empty"),
            Self::EmptyLibraryPath => write!(f, "library path must not be empty"),
            Self::DuplicateLoader(id) => write!(f, "duplicate loader {id}"),
            Self::LoaderNotFound(id) => write!(f, "loader not found {id}"),
            Self::EmptyLayerName => write!(f, "layer name must not be empty"),
            Self::DuplicateLayer(id) => write!(f, "duplicate layer {id}"),
            Self::LayerNotFound(id) => write!(f, "layer not found {id}"),
        }
    }
}

impl std::error::Error for VulkanLoaderError {}

pub struct VulkanLoader {
    loaders: BTreeMap<String, Loader>,
    layers: BTreeMap<String, Layer>,
    instance_extensions: Vec<Extension>,
    device_extensions: Vec<Extension>,
}

impl VulkanLoader {
    pub fn new() -> Self {
        Self {
            loaders: BTreeMap::new(),
            layers: BTreeMap::new(),
            instance_extensions: Vec::new(),
            device_extensions: Vec::new(),
        }
    }

    pub fn add_loader(&mut self, loader: Loader) -> Result<(), VulkanLoaderError> {
        if loader.name.trim().is_empty() {
            return Err(VulkanLoaderError::EmptyLoaderName);
        }
        if loader.library_path.as_os_str().is_empty() {
            return Err(VulkanLoaderError::EmptyLibraryPath);
        }
        let id = loader.id.clone();
        if self.loaders.contains_key(&id) {
            return Err(VulkanLoaderError::DuplicateLoader(id.clone()));
        }
        self.loaders.insert(id, loader);
        Ok(())
    }

    pub fn remove_loader(&mut self, id: &str) -> Result<(), VulkanLoaderError> {
        if !self.loaders.contains_key(id) {
            return Err(VulkanLoaderError::LoaderNotFound(id.into()));
        }
        self.loaders.remove(id);
        Ok(())
    }

    pub fn get_loader(&self, id: &str) -> Option<&Loader> {
        self.loaders.get(id)
    }

    pub fn get_loader_mut(&mut self, id: &str) -> Option<&mut Loader> {
        self.loaders.get_mut(id)
    }

    pub fn list_loaders(&self) -> impl Iterator<Item = &Loader> {
        self.loaders.values()
    }

    pub fn loader_count(&self) -> usize {
        self.loaders.len()
    }

    pub fn add_layer(&mut self, layer: Layer) -> Result<(), VulkanLoaderError> {
        if layer.name.trim().is_empty() {
            return Err(VulkanLoaderError::EmptyLayerName);
        }
        if layer.library_path.as_os_str().is_empty() {
            return Err(VulkanLoaderError::EmptyLibraryPath);
        }
        let id = layer.id.clone();
        if self.layers.contains_key(&id) {
            return Err(VulkanLoaderError::DuplicateLayer(id.clone()));
        }
        self.layers.insert(id, layer);
        Ok(())
    }

    pub fn remove_layer(&mut self, id: &str) -> Result<(), VulkanLoaderError> {
        if !self.layers.contains_key(id) {
            return Err(VulkanLoaderError::LayerNotFound(id.into()));
        }
        self.layers.remove(id);
        Ok(())
    }

    pub fn get_layer(&self, id: &str) -> Option<&Layer> {
        self.layers.get(id)
    }

    pub fn list_layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers.values()
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn add_instance_extension(&mut self, ext: Extension) {
        self.instance_extensions.push(ext);
    }

    pub fn add_device_extension(&mut self, ext: Extension) {
        self.device_extensions.push(ext);
    }

    pub fn list_instance_extensions(&self) -> &[Extension] {
        &self.instance_extensions
    }

    pub fn list_device_extensions(&self) -> &[Extension] {
        &self.device_extensions
    }

    pub fn state_path() -> PathBuf {
        if let Ok(p) = std::env::var("SIGMAOS_VULKAN_FILE") {
            return PathBuf::from(p);
        }
        let base = std::env::var("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let mut p = std::env::var("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("/tmp"));
                p.push(".local/state");
                p
            });
        base.join("sigmaos/vulkan-loader.json")
    }

    pub fn save_to(&self, path: &PathBuf) -> Result<(), String> {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Disk {
            loaders: BTreeMap<String, Loader>,
            layers: BTreeMap<String, Layer>,
            instance_extensions: Vec<Extension>,
            device_extensions: Vec<Extension>,
        }
        let d = Disk {
            loaders: self.loaders.clone(),
            layers: self.layers.clone(),
            instance_extensions: self.instance_extensions.clone(),
            device_extensions: self.device_extensions.clone(),
        };
        let j = serde_json::to_string_pretty(&d).map_err(|e| e.to_string())?;
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        // Atomic write via sibling temp file + rename; owner-only mode —
        // vulkan loader state must not be world-writable state.
        let mut tmp = path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, j).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn load_from(path: &PathBuf) -> Result<Self, String> {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Disk {
            loaders: BTreeMap<String, Loader>,
            layers: BTreeMap<String, Layer>,
            instance_extensions: Vec<Extension>,
            device_extensions: Vec<Extension>,
        }
        let txt = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let d: Disk = serde_json::from_str(&txt).map_err(|e| e.to_string())?;
        Ok(Self {
            loaders: d.loaders,
            layers: d.layers,
            instance_extensions: d.instance_extensions,
            device_extensions: d.device_extensions,
        })
    }
}

impl Default for VulkanLoader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create() {
        let m = VulkanLoader::new();
        assert_eq!(m.loader_count(), 0);
        assert_eq!(m.layer_count(), 0);
    }

    #[test]
    fn test_add_loader() {
        let mut m = VulkanLoader::new();
        let l = Loader {
            id: "l1".into(),
            name: "Mesa".into(),
            kind: LoaderType::Mesa,
            library_path: PathBuf::from("/usr/lib/libvulkan_mesa.so"),
            version: "1.3.0".into(),
            enabled: true,
        };
        m.add_loader(l).unwrap();
        assert_eq!(m.loader_count(), 1);
    }

    #[test]
    fn test_empty_name_rejected() {
        let mut m = VulkanLoader::new();
        let l = Loader {
            id: "l1".into(),
            name: "".into(),
            kind: LoaderType::Mesa,
            library_path: PathBuf::from("/usr/lib/libvulkan_mesa.so"),
            version: "1.3.0".into(),
            enabled: true,
        };
        assert!(m.add_loader(l).is_err());
    }

    #[test]
    fn test_empty_path_rejected() {
        let mut m = VulkanLoader::new();
        let l = Loader {
            id: "l1".into(),
            name: "Mesa".into(),
            kind: LoaderType::Mesa,
            library_path: PathBuf::new(),
            version: "1.3.0".into(),
            enabled: true,
        };
        assert!(m.add_loader(l).is_err());
    }

    #[test]
    fn test_duplicate_rejected() {
        let mut m = VulkanLoader::new();
        let l = Loader {
            id: "l1".into(),
            name: "Mesa".into(),
            kind: LoaderType::Mesa,
            library_path: PathBuf::from("/usr/lib/libvulkan_mesa.so"),
            version: "1.3.0".into(),
            enabled: true,
        };
        m.add_loader(l.clone()).unwrap();
        assert!(m.add_loader(l).is_err());
    }

    #[test]
    fn test_add_layer() {
        let mut m = VulkanLoader::new();
        let layer = Layer {
            id: "layer1".into(),
            name: "Validation".into(),
            kind: LayerType::Validation,
            library_path: PathBuf::from("/usr/lib/libVkLayer_khronos_validation.so"),
            enabled: true,
        };
        m.add_layer(layer).unwrap();
        assert_eq!(m.layer_count(), 1);
    }

    #[test]
    fn test_extensions() {
        let mut m = VulkanLoader::new();
        m.add_instance_extension(Extension {
            name: "VK_KHR_surface".into(),
            version: 25,
            required: true,
        });
        m.add_device_extension(Extension {
            name: "VK_KHR_swapchain".into(),
            version: 70,
            required: true,
        });
        assert_eq!(m.list_instance_extensions().len(), 1);
        assert_eq!(m.list_device_extensions().len(), 1);
    }

    #[test]
    fn test_persistence() {
        let mut m = VulkanLoader::new();
        let l = Loader {
            id: "l1".into(),
            name: "Mesa".into(),
            kind: LoaderType::Mesa,
            library_path: PathBuf::from("/usr/lib/libvulkan_mesa.so"),
            version: "1.3.0".into(),
            enabled: true,
        };
        m.add_loader(l).unwrap();
        let path = PathBuf::from("/tmp/test-vulkan.json");
        m.save_to(&path).unwrap();
        let m2 = VulkanLoader::load_from(&path).unwrap();
        assert_eq!(m2.loader_count(), 1);
        std::fs::remove_file(path).ok();
    }
}
