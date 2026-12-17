use std::path::PathBuf;
use thiserror::Error;

use crate::types::Language;

/// Structured errors returned by the OpenDub media processing engine.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("Required tool '{tool}' was not found (searched: {searched})")]
    ToolNotFound { tool: String, searched: String },

    #[error("Input file does not exist: {0}")]
    InputNotFound(PathBuf),

    #[error("Failed to probe media file '{path}': {detail}")]
    ProbeFailed { path: PathBuf, detail: String },

    #[error("No video stream found in '{0}'")]
    NoVideoStream(PathBuf),

    #[error(
        "No original audio stream available in video and no external original audio file provided"
    )]
    NoOriginalAudioAvailable,

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error(
        "Negative sync offset ({offset_ms} ms) exceeds or equals dubbed audio duration ({dub_duration_ms} ms)"
    )]
    DubOffsetExceedsDuration {
        offset_ms: i64,
        dub_duration_ms: u64,
    },

    #[error(
        "Insufficient disk space on '{path}': required {required_bytes} bytes, available {available_bytes} bytes"
    )]
    InsufficientDiskSpace {
        path: PathBuf,
        required_bytes: u64,
        available_bytes: u64,
    },

    #[error("Unsupported format or codec combination: {0}")]
    UnsupportedCombination(String),

    #[error("Failed to parse subtitle file '{path}': {detail}")]
    SubtitleParseError { path: PathBuf, detail: String },

    #[error("FFmpeg exited with code {exit_code:?}: {detail}")]
    FfmpegFailed {
        exit_code: Option<i32>,
        detail: String,
    },

    #[error("Output verification failed: {0}")]
    OutputVerificationFailed(String),

    #[error("Processing was cancelled by user")]
    Cancelled,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl EngineError {
    /// Returns a clear, user-facing localized error message.
    pub fn localized_message(&self, lang: Language) -> String {
        match (lang, self) {
            (Language::Fa, EngineError::ToolNotFound { tool, .. }) => format!(
                "ابزار سیستمی «{tool}» پیدا نشد. لطفاً FFmpeg و FFprobe را نصب کنید یا مسیر آن را در تنظیمات پیشرفته مشخص کنید."
            ),
            (Language::En, EngineError::ToolNotFound { tool, searched }) => format!(
                "Required media tool '{tool}' was not found (searched: {searched}). Please install FFmpeg or configure its path in Advanced Settings."
            ),
            (Language::Fa, EngineError::InputNotFound(path)) => {
                format!("فایل ورودی پیدا نشد: {}", path.display())
            }
            (Language::En, EngineError::InputNotFound(path)) => {
                format!("Input file was not found: {}", path.display())
            }
            (Language::Fa, EngineError::ProbeFailed { path, detail }) => format!(
                "بررسی اطلاعات فایل «{}» با خطا مواجه شد: {detail}",
                path.display()
            ),
            (Language::En, EngineError::ProbeFailed { path, detail }) => format!(
                "Failed to inspect media file '{}': {detail}",
                path.display()
            ),
            (Language::Fa, EngineError::NoVideoStream(path)) => format!(
                "هیچ جریان تصویری معتبری در فایل «{}» یافت نشد.",
                path.display()
            ),
            (Language::En, EngineError::NoVideoStream(path)) => format!(
                "No valid video stream found in '{}'.",
                path.display()
            ),
            (Language::Fa, EngineError::NoOriginalAudioAvailable) => {
                "فایل ویدیو فاقد صدای داخلی است و فایل صوتی اصلی جداگانه‌ای هم انتخاب نشده است. برای ترکیب صدا یا ترک‌های مستقل، فایل صدای اصلی را اضافه کنید یا حالت «جایگزینی صدا» را برگزینید.".to_string()
            }
            (Language::En, EngineError::NoOriginalAudioAvailable) => {
                "The video contains no embedded audio stream and no external original audio file was provided. Add an original audio file or switch to Replace Audio mode.".to_string()
            }
            (Language::Fa, EngineError::InvalidConfig(msg)) => {
                format!("تنظیمات نامعتبر است: {msg}")
            }
            (Language::En, EngineError::InvalidConfig(msg)) => {
                format!("Invalid configuration: {msg}")
            }
            (Language::Fa, EngineError::DubOffsetExceedsDuration { offset_ms, dub_duration_ms }) => format!(
                "مقدار جابه‌جایی منفی ({offset_ms} میلی‌ثانیه) از کل مدت‌زمان صدای دوبله ({dub_duration_ms} میلی‌ثانیه) بیشتر است و باعث حذف کامل صدا می‌شود."
            ),
            (Language::En, EngineError::DubOffsetExceedsDuration { offset_ms, dub_duration_ms }) => format!(
                "Negative sync offset ({offset_ms} ms) exceeds dubbed audio duration ({dub_duration_ms} ms)."
            ),
            (Language::Fa, EngineError::InsufficientDiskSpace { path, required_bytes, available_bytes }) => format!(
                "فضای خالی دیسک در مسیر «{}» کافی نیست. فضای مورد نیاز تقریبی: {} مگابایت، فضای آزاد فعلی: {} مگابایت.",
                path.display(),
                required_bytes / (1024 * 1024),
                available_bytes / (1024 * 1024),
            ),
            (Language::En, EngineError::InsufficientDiskSpace { path, required_bytes, available_bytes }) => format!(
                "Insufficient disk space at '{}'. Estimated required: {} MB, available: {} MB.",
                path.display(),
                required_bytes / (1024 * 1024),
                available_bytes / (1024 * 1024),
            ),
            (Language::Fa, EngineError::UnsupportedCombination(msg)) => {
                format!("ترکیب انتخاب‌شده پشتیبانی نمی‌شود: {msg}")
            }
            (Language::En, EngineError::UnsupportedCombination(msg)) => {
                format!("Unsupported combination: {msg}")
            }
            (Language::Fa, EngineError::SubtitleParseError { path, detail }) => format!(
                "خطا در خواندن فایل زیرنویس «{}»: {detail}",
                path.display()
            ),
            (Language::En, EngineError::SubtitleParseError { path, detail }) => format!(
                "Failed to parse subtitle file '{}': {detail}",
                path.display()
            ),
            (Language::Fa, EngineError::FfmpegFailed { exit_code, detail }) => format!(
                "پردازش FFmpeg با خطا متوقف شد (کد: {:?}): {detail}",
                exit_code
            ),
            (Language::En, EngineError::FfmpegFailed { exit_code, detail }) => format!(
                "FFmpeg processing failed (exit code: {:?}): {detail}",
                exit_code
            ),
            (Language::Fa, EngineError::OutputVerificationFailed(detail)) => {
                format!("اعتبارسنجی فایل خروجی ناموفق بود: {detail}")
            }
            (Language::En, EngineError::OutputVerificationFailed(detail)) => {
                format!("Output file verification failed: {detail}")
            }
            (Language::Fa, EngineError::Cancelled) => {
                "پردازش توسط کاربر لغو شد و فایل‌های موقت پاک‌سازی شدند.".to_string()
            }
            (Language::En, EngineError::Cancelled) => {
                "Processing was cancelled by the user and temporary files were removed.".to_string()
            }
            (Language::Fa, EngineError::Io(err)) => format!("خطای خواندن/نوشتن فایل: {err}"),
            (Language::En, EngineError::Io(err)) => format!("File I/O error: {err}"),
        }
    }
}
