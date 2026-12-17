use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::error::EngineError;

/// Optional user overrides for external media tools.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolOverrides {
    pub ffmpeg_path: Option<PathBuf>,
    pub ffprobe_path: Option<PathBuf>,
}

/// Resolved executable paths for FFmpeg and FFprobe.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaTools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub ffmpeg_version: String,
    pub capabilities: FfmpegCapabilities,
}

/// Runtime capabilities probed from the active FFmpeg binary.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FfmpegCapabilities {
    pub has_libx264: bool,
    pub has_libx265: bool,
    pub has_libvpx_vp9: bool,
    pub has_libsvtav1: bool,
    pub has_aac: bool,
    pub has_libopus: bool,
    pub has_libmp3lame: bool,
    pub has_flac: bool,
    pub has_libass: bool,
    pub has_alimiter: bool,
    pub has_color: bool,
    pub has_concat: bool,
    pub has_loudnorm: bool,
}

impl MediaTools {
    /// Discovers FFmpeg and FFprobe and inspects supported encoders and filters.
    pub fn discover(overrides: &ToolOverrides) -> Result<Self, EngineError> {
        let (ffmpeg_res, ff_searched) = resolve_binary(
            overrides.ffmpeg_path.as_deref(),
            "OPENDUB_FFMPEG_PATH",
            "ffmpeg",
        );

        let ffmpeg = ffmpeg_res.ok_or(EngineError::ToolNotFound {
            tool: "ffmpeg".to_string(),
            searched: ff_searched,
        })?;

        let (ffprobe_res, fp_searched) = resolve_binary(
            overrides.ffprobe_path.as_deref(),
            "OPENDUB_FFPROBE_PATH",
            "ffprobe",
        );

        let ffprobe = ffprobe_res.ok_or(EngineError::ToolNotFound {
            tool: "ffprobe".to_string(),
            searched: fp_searched,
        })?;

        let ffmpeg_version = read_version(&ffmpeg);
        let capabilities = probe_capabilities(&ffmpeg);

        Ok(Self {
            ffmpeg,
            ffprobe,
            ffmpeg_version,
            capabilities,
        })
    }
}

fn resolve_binary(
    override_path: Option<&Path>,
    env_var: &str,
    name: &str,
) -> (Option<PathBuf>, String) {
    let mut searched = Vec::new();

    if let Some(p) = override_path {
        searched.push(p.display().to_string());
        if is_executable(p) {
            return (Some(p.to_path_buf()), searched.join(", "));
        }
    }

    if let Ok(env_val) = env::var(env_var) {
        let p = PathBuf::from(env_val.trim());
        if !env_val.trim().is_empty() {
            searched.push(p.display().to_string());
            if is_executable(&p) {
                return (Some(p), searched.join(", "));
            }
        }
    }

    // Check bundled AppDir / sibling locations first so AppImage stays self-contained.
    if let Ok(appdir) = env::var("APPDIR") {
        let candidate = PathBuf::from(appdir).join("usr/bin").join(name);
        searched.push(candidate.display().to_string());
        if is_executable(&candidate) {
            return (Some(candidate), searched.join(", "));
        }
    }

    if let Ok(exe) = env::current_exe()
        && let Some(parent) = exe.parent()
    {
        for rel in ["", "bin", "../bin", "../lib/opendub-studio"] {
            let candidate = if rel.is_empty() {
                parent.join(name)
            } else {
                parent.join(rel).join(name)
            };
            searched.push(candidate.display().to_string());
            if is_executable(&candidate) {
                return (Some(candidate), searched.join(", "));
            }
        }
    }

    if let Ok(path_env) = env::var("PATH") {
        for dir in env::split_paths(&path_env) {
            let candidate = dir.join(name);
            searched.push(candidate.display().to_string());
            if is_executable(&candidate) {
                return (Some(candidate), searched.join(", "));
            }
        }
    }

    (None, searched.join(", "))
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            return (meta.permissions().mode() & 0o111) != 0;
        }
    }
    true
}

fn read_version(ffmpeg: &Path) -> String {
    Command::new(ffmpeg)
        .arg("-version")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|txt| txt.lines().next().map(|l| l.trim().to_string()))
        .unwrap_or_else(|| "ffmpeg (unknown version)".to_string())
}

fn probe_capabilities(ffmpeg: &Path) -> FfmpegCapabilities {
    let encoders_out = Command::new(ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let filters_out = Command::new(ffmpeg)
        .args(["-hide_banner", "-filters"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let encoders = extract_names(&encoders_out, 1);
    let filters = extract_names(&filters_out, 1);

    FfmpegCapabilities {
        has_libx264: encoders.contains("libx264"),
        has_libx265: encoders.contains("libx265"),
        has_libvpx_vp9: encoders.contains("libvpx-vp9"),
        has_libsvtav1: encoders.contains("libsvtav1"),
        has_aac: encoders.contains("aac"),
        has_libopus: encoders.contains("libopus"),
        has_libmp3lame: encoders.contains("libmp3lame"),
        has_flac: encoders.contains("flac"),
        has_libass: filters.contains("ass") && filters.contains("subtitles"),
        has_alimiter: filters.contains("alimiter"),
        has_color: filters.contains("color"),
        has_concat: filters.contains("concat"),
        has_loudnorm: filters.contains("loudnorm"),
    }
}

fn extract_names(output: &str, col_idx: usize) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('-')
            || trimmed.starts_with("Encoders")
            || trimmed.starts_with("Filters")
        {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if let Some(name) = parts.get(col_idx) {
            set.insert((*name).to_string());
        }
    }
    set
}

/// Lists installed font families on the system, prioritizing Persian-capable fonts first.
pub fn list_available_fonts() -> Vec<String> {
    let mut fonts = Vec::new();
    let mut seen = HashSet::new();

    for preferred in [
        "Vazirmatn",
        "Noto Naskh Arabic",
        "Noto Kufi Arabic",
        "DejaVu Sans",
    ] {
        if let Ok(out) = Command::new("fc-match")
            .args(["-f", "%{family}\n", preferred])
            .output()
            && out.status.success()
        {
            let name = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() && seen.insert(name.clone()) {
                fonts.push(name);
            }
        }
    }

    if let Ok(out) = Command::new("fc-list").args([":", "family"]).output()
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        let mut rest: Vec<String> = Vec::new();
        for line in text.lines() {
            for fam in line.split(',') {
                let clean = fam.trim().to_string();
                if !clean.is_empty() && seen.insert(clean.clone()) {
                    rest.push(clean);
                }
            }
        }
        rest.sort();
        fonts.extend(rest);
    }

    if fonts.is_empty() {
        fonts.push("Vazirmatn".to_string());
        fonts.push("DejaVu Sans".to_string());
    }

    fonts
}
