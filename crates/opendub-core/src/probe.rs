use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::tools::MediaTools;

/// Exact rational representation (e.g., frame rate `30000/1001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rational {
    pub num: u32,
    pub den: u32,
}

impl Rational {
    pub fn as_f64(self) -> f64 {
        if self.den == 0 {
            0.0
        } else {
            f64::from(self.num) / f64::from(self.den)
        }
    }

    pub fn format_ffmpeg(self) -> String {
        if self.den == 1 {
            self.num.to_string()
        } else {
            format!("{}/{}", self.num, self.den)
        }
    }
}

/// Extracted metadata for a video stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoStreamInfo {
    pub stream_index: usize,
    pub codec_name: String,
    pub profile: Option<String>,
    pub width: u32,
    pub height: u32,
    pub sample_aspect_ratio: String,
    pub display_aspect_ratio: Option<String>,
    pub pix_fmt: Option<String>,
    pub r_frame_rate: Rational,
    pub avg_frame_rate: Rational,
    /// Chosen stable frame rate for filter graphs and black-screen generation.
    pub effective_fps: Rational,
    pub start_time_ms: i64,
    pub duration_ms: Option<u64>,
    pub bit_rate: Option<u64>,
    pub nb_frames: Option<u64>,
}

/// Extracted metadata for an audio stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioStreamInfo {
    pub stream_index: usize,
    pub audio_ordinal: usize,
    pub codec_name: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub channel_layout: Option<String>,
    pub start_time_ms: i64,
    pub duration_ms: Option<u64>,
    pub bit_rate: Option<u64>,
    pub language: Option<String>,
    pub title: Option<String>,
}

/// Extracted metadata for an embedded subtitle stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleStreamInfo {
    pub stream_index: usize,
    pub subtitle_ordinal: usize,
    pub codec_name: String,
    pub language: Option<String>,
    pub title: Option<String>,
}

/// Complete FFprobe inspection result for a media container or audio file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaProbe {
    pub path: PathBuf,
    pub format_name: String,
    pub file_size_bytes: u64,
    pub format_start_time_ms: i64,
    pub format_duration_ms: u64,
    pub bit_rate: Option<u64>,
    pub video_streams: Vec<VideoStreamInfo>,
    pub audio_streams: Vec<AudioStreamInfo>,
    pub subtitle_streams: Vec<SubtitleStreamInfo>,
}

impl MediaProbe {
    pub fn primary_video(&self) -> Option<&VideoStreamInfo> {
        self.video_streams.first()
    }

    pub fn primary_audio(&self) -> Option<&AudioStreamInfo> {
        self.audio_streams.first()
    }

    /// Best-known duration of the first video stream, falling back to container duration.
    pub fn video_duration_ms(&self) -> u64 {
        self.primary_video()
            .and_then(|v| v.duration_ms)
            .filter(|&d| d > 0)
            .unwrap_or(self.format_duration_ms)
    }

    /// Best-known duration of a given audio ordinal, falling back to container duration.
    pub fn audio_duration_ms(&self, audio_ordinal: usize) -> u64 {
        self.audio_streams
            .get(audio_ordinal)
            .and_then(|a| a.duration_ms)
            .filter(|&d| d > 0)
            .unwrap_or(self.format_duration_ms)
    }
}

#[derive(Debug, Deserialize)]
struct FfprobeRaw {
    format: Option<FfprobeFormatRaw>,
    streams: Option<Vec<FfprobeStreamRaw>>,
    error: Option<FfprobeErrorRaw>,
}

#[derive(Debug, Deserialize)]
struct FfprobeErrorRaw {
    string: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormatRaw {
    format_name: Option<String>,
    duration: Option<String>,
    start_time: Option<String>,
    size: Option<String>,
    bit_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStreamRaw {
    index: Option<usize>,
    codec_type: Option<String>,
    codec_name: Option<String>,
    profile: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    sample_aspect_ratio: Option<String>,
    display_aspect_ratio: Option<String>,
    pix_fmt: Option<String>,
    r_frame_rate: Option<String>,
    avg_frame_rate: Option<String>,
    start_time: Option<String>,
    duration: Option<String>,
    bit_rate: Option<String>,
    nb_frames: Option<String>,
    sample_rate: Option<String>,
    channels: Option<u32>,
    channel_layout: Option<String>,
    tags: Option<HashMap<String, String>>,
}

/// Probes a video or audio file using `ffprobe` JSON output.
pub fn probe_media(tools: &MediaTools, path: &Path) -> Result<MediaProbe, EngineError> {
    if !path.is_file() {
        return Err(EngineError::InputNotFound(path.to_path_buf()));
    }

    let out = Command::new(&tools.ffprobe)
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            "-show_error",
        ])
        .arg(path)
        .output()?;

    let stdout_str = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() && stdout_str.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(EngineError::ProbeFailed {
            path: path.to_path_buf(),
            detail: if err.is_empty() {
                "ffprobe exited with failure".to_string()
            } else {
                err
            },
        });
    }

    let parsed: FfprobeRaw =
        serde_json::from_str(&stdout_str).map_err(|e| EngineError::ProbeFailed {
            path: path.to_path_buf(),
            detail: format!("Invalid ffprobe JSON: {e}"),
        })?;

    if let Some(err) = parsed.error {
        return Err(EngineError::ProbeFailed {
            path: path.to_path_buf(),
            detail: err
                .string
                .unwrap_or_else(|| "Unknown ffprobe error".to_string()),
        });
    }

    let format = parsed.format.ok_or_else(|| EngineError::ProbeFailed {
        path: path.to_path_buf(),
        detail: "Missing format metadata".to_string(),
    })?;

    let file_size_bytes = format
        .size
        .as_deref()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| std::fs::metadata(path).ok().map(|m| m.len()))
        .unwrap_or(0);

    let format_duration_ms = parse_seconds_ms(format.duration.as_deref()).unwrap_or(0);
    let format_start_time_ms = parse_signed_seconds_ms(format.start_time.as_deref()).unwrap_or(0);
    let format_bit_rate = format
        .bit_rate
        .as_deref()
        .and_then(|s| s.parse::<u64>().ok());

    let mut video_streams = Vec::new();
    let mut audio_streams = Vec::new();
    let mut subtitle_streams = Vec::new();

    for (fallback_idx, st) in parsed.streams.unwrap_or_default().into_iter().enumerate() {
        let stream_index = st.index.unwrap_or(fallback_idx);
        let codec_type = st.codec_type.as_deref().unwrap_or("");
        let codec_name = st
            .codec_name
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        let tags = st.tags.unwrap_or_default();
        let stream_dur_ms = extract_stream_duration_ms(&st.duration, &tags);
        let start_time_ms = parse_signed_seconds_ms(st.start_time.as_deref()).unwrap_or(0);

        match codec_type {
            "video" => {
                // Skip attached album art images in audio files (e.g. MP3 cover art) when codec is mjpeg/png and fps is 90000/1 or 0/0 without real frames if needed?
                // Actually keep video streams unless width/height == 0; cover art usually has disposition attached_pic, we check dimensions > 0.
                let width = st.width.unwrap_or(0);
                let height = st.height.unwrap_or(0);
                if width == 0 || height == 0 {
                    continue;
                }
                let r_fps = parse_rational(st.r_frame_rate.as_deref())
                    .unwrap_or(Rational { num: 30, den: 1 });
                let avg_fps = parse_rational(st.avg_frame_rate.as_deref()).unwrap_or(r_fps);
                let effective_fps = choose_effective_fps(r_fps, avg_fps);
                let sar = normalize_sar(st.sample_aspect_ratio.as_deref());

                video_streams.push(VideoStreamInfo {
                    stream_index,
                    codec_name,
                    profile: st.profile,
                    width,
                    height,
                    sample_aspect_ratio: sar,
                    display_aspect_ratio: st.display_aspect_ratio,
                    pix_fmt: st.pix_fmt,
                    r_frame_rate: r_fps,
                    avg_frame_rate: avg_fps,
                    effective_fps,
                    start_time_ms,
                    duration_ms: stream_dur_ms,
                    bit_rate: st.bit_rate.as_deref().and_then(|s| s.parse::<u64>().ok()),
                    nb_frames: st.nb_frames.as_deref().and_then(|s| s.parse::<u64>().ok()),
                });
            }
            "audio" => {
                let audio_ordinal = audio_streams.len();
                let language = find_tag_ci(&tags, "language");
                let title = find_tag_ci(&tags, "title");
                audio_streams.push(AudioStreamInfo {
                    stream_index,
                    audio_ordinal,
                    codec_name,
                    sample_rate: st
                        .sample_rate
                        .as_deref()
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(48000),
                    channels: st.channels.unwrap_or(2),
                    channel_layout: st.channel_layout,
                    start_time_ms,
                    duration_ms: stream_dur_ms,
                    bit_rate: st.bit_rate.as_deref().and_then(|s| s.parse::<u64>().ok()),
                    language,
                    title,
                });
            }
            "subtitle" => {
                let subtitle_ordinal = subtitle_streams.len();
                let language = find_tag_ci(&tags, "language");
                let title = find_tag_ci(&tags, "title");
                subtitle_streams.push(SubtitleStreamInfo {
                    stream_index,
                    subtitle_ordinal,
                    codec_name,
                    language,
                    title,
                });
            }
            _ => {}
        }
    }

    // Fallback: if format_duration_ms was 0 (rare in raw elementary streams), derive from max stream duration.
    let final_format_dur = if format_duration_ms > 0 {
        format_duration_ms
    } else {
        video_streams
            .iter()
            .filter_map(|v| v.duration_ms)
            .chain(audio_streams.iter().filter_map(|a| a.duration_ms))
            .max()
            .unwrap_or(0)
    };

    Ok(MediaProbe {
        path: path.to_path_buf(),
        format_name: format.format_name.unwrap_or_else(|| "unknown".to_string()),
        file_size_bytes,
        format_start_time_ms,
        format_duration_ms: final_format_dur,
        bit_rate: format_bit_rate,
        video_streams,
        audio_streams,
        subtitle_streams,
    })
}

fn find_tag_ci(tags: &HashMap<String, String>, key: &str) -> Option<String> {
    tags.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.clone())
}

fn extract_stream_duration_ms(
    stream_duration: &Option<String>,
    tags: &HashMap<String, String>,
) -> Option<u64> {
    if let Some(ms) = parse_seconds_ms(stream_duration.as_deref())
        && ms > 0
    {
        return Some(ms);
    }
    // MKV and WebM commonly store stream duration in DURATION or DURATION-eng tags.
    for (k, v) in tags {
        if (k.eq_ignore_ascii_case("DURATION") || k.to_ascii_uppercase().starts_with("DURATION-"))
            && let Some(ms) = parse_hms_duration_ms(v)
        {
            return Some(ms);
        }
    }
    None
}

pub fn parse_seconds_ms(raw: Option<&str>) -> Option<u64> {
    let val = raw?.trim().parse::<f64>().ok()?;
    if val.is_finite() && val >= 0.0 {
        Some((val * 1000.0).round() as u64)
    } else {
        None
    }
}

pub fn parse_signed_seconds_ms(raw: Option<&str>) -> Option<i64> {
    let val = raw?.trim().parse::<f64>().ok()?;
    if val.is_finite() {
        Some((val * 1000.0).round() as i64)
    } else {
        None
    }
}

/// Parses `HH:MM:SS.nnnnnnnnn` duration tags used in Matroska/WebM.
pub fn parse_hms_duration_ms(raw: &str) -> Option<u64> {
    let parts: Vec<&str> = raw.trim().split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let hours: u64 = parts[0].parse().ok()?;
    let mins: u64 = parts[1].parse().ok()?;
    let secs: f64 = parts[2].parse().ok()?;
    if !secs.is_finite() || secs < 0.0 {
        return None;
    }
    let total_ms = ((hours * 3600 + mins * 60) as f64 * 1000.0 + secs * 1000.0).round();
    Some(total_ms as u64)
}

pub fn parse_rational(raw: Option<&str>) -> Option<Rational> {
    let s = raw?.trim();
    if let Some((n, d)) = s.split_once('/') {
        let num = n.parse::<u32>().ok()?;
        let den = d.parse::<u32>().ok()?;
        if num > 0 && den > 0 {
            return Some(Rational { num, den });
        }
    } else if let Ok(v) = s.parse::<f64>()
        && v.is_finite()
        && v > 0.0
    {
        return Some(Rational {
            num: (v * 1000.0).round() as u32,
            den: 1000,
        });
    }
    None
}

fn choose_effective_fps(r_fps: Rational, avg_fps: Rational) -> Rational {
    let r_val = r_fps.as_f64();
    let avg_val = avg_fps.as_f64();

    // Guard against WebM/MKV containers reporting timebase 1000/1 as r_frame_rate.
    if r_val > 240.0 || r_val < 1.0 {
        if (1.0..=240.0).contains(&avg_val) {
            return avg_fps;
        }
        return Rational { num: 30, den: 1 };
    }

    if (1.0..=240.0).contains(&avg_val) && (r_val - avg_val).abs() > 5.0 {
        return avg_fps;
    }

    r_fps
}

fn normalize_sar(raw: Option<&str>) -> String {
    match raw.map(str::trim) {
        Some(s) if !s.is_empty() && s != "0:1" && s != "0/1" && s != "N/A" => s.replace(':', "/"),
        _ => "1/1".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mkv_hms_duration_tag() {
        assert_eq!(parse_hms_duration_ms("00:07:00.000000000"), Some(420_000));
        assert_eq!(parse_hms_duration_ms("00:30:05.125000000"), Some(1_805_125));
    }

    #[test]
    fn guards_against_1000fps_webm_timebase() {
        let r = Rational { num: 1000, den: 1 };
        let avg = Rational {
            num: 30000,
            den: 1001,
        };
        assert_eq!(choose_effective_fps(r, avg), avg);
    }
}
