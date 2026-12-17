use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// UI and diagnostic message language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Fa,
    En,
}

/// Output container format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    #[default]
    Mp4,
    Mkv,
    Webm,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            OutputFormat::Mp4 => "mp4",
            OutputFormat::Mkv => "mkv",
            OutputFormat::Webm => "webm",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            OutputFormat::Mp4 => "MP4",
            OutputFormat::Mkv => "MKV",
            OutputFormat::Webm => "WebM",
        }
    }

    pub fn supports_video_codec(self, codec: &str) -> bool {
        let c = codec.to_ascii_lowercase();
        match self {
            OutputFormat::Mp4 => matches!(
                c.as_str(),
                "h264" | "hevc" | "h265" | "av1" | "vp9" | "mpeg4"
            ),
            OutputFormat::Mkv => true,
            OutputFormat::Webm => matches!(c.as_str(), "vp8" | "vp9" | "av1"),
        }
    }

    pub fn supports_audio_codec(self, codec: &str) -> bool {
        let c = codec.to_ascii_lowercase();
        match self {
            OutputFormat::Mp4 => matches!(
                c.as_str(),
                "aac" | "mp3" | "ac3" | "eac3" | "alac" | "opus" | "flac"
            ),
            OutputFormat::Mkv => true,
            OutputFormat::Webm => matches!(c.as_str(), "opus" | "vorbis"),
        }
    }
}

/// Primary audio routing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioMode {
    /// Remove original audio and replace with dubbed audio.
    #[default]
    Replace,
    /// Mix original audio and dubbed audio into a single track.
    Mix,
    /// Keep dubbed audio and original audio as independent selectable tracks.
    SeparateTracks,
}

/// Behavior after dubbed audio finishes when dub is shorter than video in Replace mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortDubTailPolicy {
    /// Pad the remainder of the video with silence.
    #[default]
    Silence,
    /// Smoothly fade back to the original audio for the remainder of the video.
    OriginalAudio,
}

/// Source selection for original video audio.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginalAudioSource {
    /// Automatically pick the first embedded audio stream in the main video (if present).
    #[default]
    AutoEmbedded,
    /// Pick a specific 0-based audio stream index inside the main video.
    EmbeddedIndex(usize),
    /// Use an external audio file as the original audio source.
    External(PathBuf),
    /// Do not use any original audio stream.
    None,
}

/// Mixing parameters for Mix mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixSettings {
    /// Gain factor for original audio (0.0 ..= 2.0, default 0.25).
    pub original_volume: f32,
    /// Gain factor for dubbed audio (0.0 ..= 2.0, default 1.0).
    pub dub_volume: f32,
    /// Fade-in / fade-out duration in milliseconds (0 ..= 5000).
    pub fade_ms: u32,
    /// Apply lookahead limiter to avoid clipping peaks.
    pub prevent_clipping: bool,
    /// Optional EBU R128 loudness normalization after mix.
    pub loudnorm: bool,
}

impl Default for MixSettings {
    fn default() -> Self {
        Self {
            original_volume: 0.25,
            dub_volume: 1.0,
            fade_ms: 50,
            prevent_clipping: true,
            loudnorm: false,
        }
    }
}

/// Which subtitle tracks to include.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleSourceMode {
    #[default]
    None,
    OriginalOnly,
    TranslatedOnly,
    Bilingual,
}

/// How subtitles should be written into the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleEmbedMode {
    /// Muxed as selectable soft track(s).
    #[default]
    Soft,
    /// Burned directly onto the video frames using libass.
    Hardcoded,
}

/// Ordering of top vs bottom line in bilingual subtitles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BilingualOrder {
    #[default]
    TranslatedTopOriginalBottom,
    OriginalTopTranslatedBottom,
}

/// Vertical anchor position for hardcoded subtitles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitlePosition {
    #[default]
    Bottom,
    Middle,
    Top,
}

/// Background styling for hardcoded subtitles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleBackground {
    OutlineOnly,
    OpaqueBox,
    #[default]
    TranslucentBox,
}

/// Visual configuration for subtitle rendering (especially hardcoded Persian/RTL & bilingual).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleStyle {
    pub font_name: String,
    pub font_size: u32,
    /// Hex color string `#RRGGBB` for primary/translated track.
    pub primary_color: String,
    /// Hex color string `#RRGGBB` for secondary/original track in bilingual mode.
    pub secondary_color: String,
    /// Hex color string `#RRGGBB` for box/outline background.
    pub back_color: String,
    pub background: SubtitleBackground,
    pub position: SubtitlePosition,
    pub margin_v: u32,
    pub bold: bool,
    pub bilingual_order: BilingualOrder,
    pub force_rtl: bool,
}

impl Default for SubtitleStyle {
    fn default() -> Self {
        Self {
            font_name: "Vazirmatn".to_string(),
            font_size: 26,
            primary_color: "#FFFFFF".to_string(),
            secondary_color: "#FFD54F".to_string(),
            back_color: "#000000".to_string(),
            background: SubtitleBackground::TranslucentBox,
            position: SubtitlePosition::Bottom,
            margin_v: 28,
            bold: false,
            bilingual_order: BilingualOrder::TranslatedTopOriginalBottom,
            force_rtl: true,
        }
    }
}

/// Video encoder choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoCodec {
    /// Stream copy whenever possible; automatically selects container-default high quality when re-encoding is required.
    #[default]
    AutoOrCopy,
    H264,
    H265,
    Vp9,
    Av1,
}

/// Audio encoder choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCodec {
    #[default]
    Auto,
    Aac,
    Opus,
    Mp3,
    Flac,
    Copy,
}

/// Quality preset controlling CRF and encoding speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityPreset {
    /// Prefer stream copy; if re-encode is necessary, use near-visually-lossless settings.
    #[default]
    PreserveOriginal,
    High,
    Balanced,
    Compact,
}

/// Target output video resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetResolution {
    #[default]
    Original,
    P2160,
    P1080,
    P720,
    P480,
    Custom {
        width: u32,
        height: u32,
    },
}

/// Output encoding & container settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputSettings {
    pub format: OutputFormat,
    pub quality_preset: QualityPreset,
    pub video_codec: VideoCodec,
    pub audio_codec: AudioCodec,
    pub resolution: TargetResolution,
    /// Optional explicit video bitrate in kbps (overrides CRF when set).
    pub video_bitrate_kbps: Option<u32>,
    /// Optional explicit audio bitrate in kbps (default 192 kbps for AAC/MP3, 128 kbps for Opus).
    pub audio_bitrate_kbps: Option<u32>,
    /// Optional target audio sample rate in Hz (e.g. 48000).
    pub sample_rate_hz: Option<u32>,
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            format: OutputFormat::Mp4,
            quality_preset: QualityPreset::PreserveOriginal,
            video_codec: VideoCodec::AutoOrCopy,
            audio_codec: AudioCodec::Auto,
            resolution: TargetResolution::Original,
            video_bitrate_kbps: None,
            audio_bitrate_kbps: None,
            sample_rate_hz: None,
        }
    }
}

/// Complete processing job specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobConfig {
    pub video_path: PathBuf,
    pub dub_audio_path: PathBuf,
    pub output_path: PathBuf,
    pub original_audio_source: OriginalAudioSource,
    pub audio_mode: AudioMode,
    pub short_dub_tail_policy: ShortDubTailPolicy,
    pub sync_offset_ms: i64,
    pub mix_settings: MixSettings,
    pub subtitle_source_mode: SubtitleSourceMode,
    pub subtitle_embed_mode: SubtitleEmbedMode,
    pub original_subtitle_path: Option<PathBuf>,
    pub translated_subtitle_path: Option<PathBuf>,
    pub bilingual_subtitle_path: Option<PathBuf>,
    pub subtitle_style: SubtitleStyle,
    pub output: OutputSettings,
    pub dub_language_tag: String,
    pub original_language_tag: String,
    pub translated_sub_language_tag: String,
    pub original_sub_language_tag: String,
    /// Whether to run an ffprobe integrity check on the finished output before committing.
    pub verify_output: bool,
}

impl JobConfig {
    pub fn new(video_path: PathBuf, dub_audio_path: PathBuf, output_path: PathBuf) -> Self {
        Self {
            video_path,
            dub_audio_path,
            output_path,
            original_audio_source: OriginalAudioSource::AutoEmbedded,
            audio_mode: AudioMode::Replace,
            short_dub_tail_policy: ShortDubTailPolicy::Silence,
            sync_offset_ms: 0,
            mix_settings: MixSettings::default(),
            subtitle_source_mode: SubtitleSourceMode::None,
            subtitle_embed_mode: SubtitleEmbedMode::Soft,
            original_subtitle_path: None,
            translated_subtitle_path: None,
            bilingual_subtitle_path: None,
            subtitle_style: SubtitleStyle::default(),
            output: OutputSettings::default(),
            dub_language_tag: "fas".to_string(),
            original_language_tag: "eng".to_string(),
            translated_sub_language_tag: "fas".to_string(),
            original_sub_language_tag: "eng".to_string(),
            verify_output: true,
        }
    }
}

/// Nine required UI/engine processing stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessingStage {
    Ready,
    InspectingInputs,
    Preparing,
    MuxingAudioVideo,
    Encoding,
    WritingOutput,
    Completed,
    Failed,
    Cancelled,
}

impl ProcessingStage {
    pub fn label(self, lang: Language) -> &'static str {
        match (lang, self) {
            (Language::Fa, ProcessingStage::Ready) => "آماده",
            (Language::En, ProcessingStage::Ready) => "Ready",
            (Language::Fa, ProcessingStage::InspectingInputs) => "در حال بررسی ورودی‌ها",
            (Language::En, ProcessingStage::InspectingInputs) => "Inspecting inputs",
            (Language::Fa, ProcessingStage::Preparing) => "در حال آماده‌سازی",
            (Language::En, ProcessingStage::Preparing) => "Preparing",
            (Language::Fa, ProcessingStage::MuxingAudioVideo) => "در حال ترکیب صدا و تصویر",
            (Language::En, ProcessingStage::MuxingAudioVideo) => "Combining audio and video",
            (Language::Fa, ProcessingStage::Encoding) => "در حال رمزگذاری",
            (Language::En, ProcessingStage::Encoding) => "Encoding",
            (Language::Fa, ProcessingStage::WritingOutput) => "در حال نوشتن فایل خروجی",
            (Language::En, ProcessingStage::WritingOutput) => "Writing output file",
            (Language::Fa, ProcessingStage::Completed) => "تکمیل‌شده",
            (Language::En, ProcessingStage::Completed) => "Completed",
            (Language::Fa, ProcessingStage::Failed) => "ناموفق",
            (Language::En, ProcessingStage::Failed) => "Failed",
            (Language::Fa, ProcessingStage::Cancelled) => "لغوشده",
            (Language::En, ProcessingStage::Cancelled) => "Cancelled",
        }
    }
}

/// Real-time progress snapshot emitted during processing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressUpdate {
    pub stage: ProcessingStage,
    pub percentage: f64,
    pub elapsed_ms: u64,
    pub eta_ms: Option<u64>,
    pub speed_x: Option<f64>,
    pub output_bytes: u64,
    pub fps: Option<f64>,
    pub detail: Option<String>,
}

/// Final completion summary returned after successful execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobReport {
    pub output_path: PathBuf,
    pub output_bytes: u64,
    pub elapsed_ms: u64,
    pub expected_duration_ms: u64,
    pub actual_duration_ms: Option<u64>,
    pub black_tail_ms: u64,
    pub video_stream_copied: bool,
    pub warnings: Vec<String>,
}
