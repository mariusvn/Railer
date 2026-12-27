//! Shader sources: embedded in the game, and read again from the source folder in development.

use std::borrow::Cow;
use std::path::Path;

use super::watched_file::WatchedFile;

pub struct ShaderFile {
    pub name: &'static str,
    pub source: Cow<'static, str>,
    file: WatchedFile,
}

impl ShaderFile {
    fn new(name: &'static str, source: &'static str) -> Self {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/renderer/shaders");
        Self {
            name,
            source: Cow::Borrowed(source),
            file: WatchedFile::new(Path::new(directory).join(name)),
        }
    }

    fn reload(&mut self) -> bool {
        match self.file.read_if_changed() {
            Some(source) if source != self.source => {
                self.source = Cow::Owned(source);
                true
            }
            _ => false,
        }
    }
}

pub struct ShaderSources {
    pub fullscreen: ShaderFile,
    pub safety_net: ShaderFile,
    pub scene: ShaderFile,
    pub tone_mapping: ShaderFile,
}

impl ShaderSources {
    pub fn embedded() -> Self {
        Self {
            fullscreen: ShaderFile::new("fullscreen.wgsl", include_str!("shaders/fullscreen.wgsl")),
            safety_net: ShaderFile::new("safety_net.wgsl", include_str!("shaders/safety_net.wgsl")),
            scene: ShaderFile::new("scene.wgsl", include_str!("shaders/scene.wgsl")),
            tone_mapping: ShaderFile::new(
                "tone_mapping.wgsl",
                include_str!("shaders/tone_mapping.wgsl"),
            ),
        }
    }

    /// Returns true when at least one source changed.
    pub fn reload(&mut self) -> bool {
        let mut has_changed = false;
        for shader in [
            &mut self.fullscreen,
            &mut self.safety_net,
            &mut self.scene,
            &mut self.tone_mapping,
        ] {
            has_changed |= shader.reload();
        }
        has_changed
    }
}
