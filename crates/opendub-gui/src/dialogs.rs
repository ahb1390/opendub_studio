use std::path::PathBuf;

use gtk4::prelude::*;
use gtk4::{FileChooserAction, FileChooserNative, FileFilter, ResponseType, Window, gdk};

#[derive(Debug, Clone, Copy)]
pub enum FilePickerKind {
    Video,
    Audio,
    Subtitle,
    SaveOutput,
    Executable,
}

/// Opens a native desktop file chooser compatible with GTK >= 4.6.
#[allow(deprecated)]
pub fn open_file_picker<F>(
    parent: &Window,
    title: &str,
    accept_label: &str,
    cancel_label: &str,
    kind: FilePickerKind,
    suggested_name: Option<&str>,
    on_selected: F,
) where
    F: Fn(PathBuf) + 'static,
{
    let action = match kind {
        FilePickerKind::SaveOutput => FileChooserAction::Save,
        _ => FileChooserAction::Open,
    };

    let dialog = FileChooserNative::new(
        Some(title),
        Some(parent),
        action,
        Some(accept_label),
        Some(cancel_label),
    );

    if let Some(name) = suggested_name {
        dialog.set_current_name(name);
    }

    let filter = FileFilter::new();
    match kind {
        FilePickerKind::Video => {
            filter.set_name(Some("Video Files (MP4, MKV, WebM, MOV, AVI)"));
            for pat in [
                "*.mp4", "*.mkv", "*.webm", "*.mov", "*.avi", "*.m4v", "*.ts",
            ] {
                filter.add_pattern(pat);
            }
            dialog.add_filter(&filter);
        }
        FilePickerKind::Audio => {
            filter.set_name(Some("Audio Files (WAV, MP3, FLAC, AAC, M4A, OGG)"));
            for pat in [
                "*.wav", "*.mp3", "*.flac", "*.aac", "*.m4a", "*.ogg", "*.opus", "*.mka",
            ] {
                filter.add_pattern(pat);
            }
            dialog.add_filter(&filter);
        }
        FilePickerKind::Subtitle => {
            filter.set_name(Some("Subtitles (SRT, VTT, ASS)"));
            for pat in ["*.srt", "*.vtt", "*.ass", "*.ssa"] {
                filter.add_pattern(pat);
            }
            dialog.add_filter(&filter);
        }
        FilePickerKind::SaveOutput => {
            filter.set_name(Some("Output Video (MP4, MKV, WebM)"));
            for pat in ["*.mp4", "*.mkv", "*.webm"] {
                filter.add_pattern(pat);
            }
            dialog.add_filter(&filter);
        }
        FilePickerKind::Executable => {}
    }

    let all_filter = FileFilter::new();
    all_filter.set_name(Some("All Files"));
    all_filter.add_pattern("*");
    dialog.add_filter(&all_filter);

    let keep_alive = std::rc::Rc::new(std::cell::RefCell::new(Some(dialog.clone())));
    dialog.connect_response(move |d, response| {
        if response == ResponseType::Accept {
            if let Some(file) = d.file() {
                if let Some(path) = file.path() {
                    on_selected(path);
                }
            }
        }
        d.destroy();
        *keep_alive.borrow_mut() = None;
    });
    dialog.show();
}

pub fn rgba_to_hex(rgba: &gdk::RGBA) -> String {
    let r = (rgba.red().clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgba.green().clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgba.blue().clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn hex_to_rgba(hex: &str) -> gdk::RGBA {
    gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::WHITE)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DroppedRole {
    Video,
    Audio,
    Subtitle,
    Unknown,
}

pub fn classify_dropped_path(path: &std::path::Path) -> DroppedRole {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "ts" | "flv" => DroppedRole::Video,
        "wav" | "mp3" | "flac" | "aac" | "m4a" | "ogg" | "opus" | "mka" | "wma" => {
            DroppedRole::Audio
        }
        "srt" | "vtt" | "ass" | "ssa" => DroppedRole::Subtitle,
        _ => DroppedRole::Unknown,
    }
}
