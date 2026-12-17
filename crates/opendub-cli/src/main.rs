use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use opendub_core::{
    AudioCodec, AudioMode, BilingualOrder, CancelToken, JobConfig, Language, OpenDubEngine,
    OriginalAudioSource, OutputFormat, QualityPreset, ShortDubTailPolicy, SubtitleBackground,
    SubtitleEmbedMode, SubtitlePosition, SubtitleSourceMode, TargetResolution, ToolOverrides,
    VideoCodec, VideoProcessingMode, list_available_fonts, probe_subtitle_file,
};

#[derive(Debug, Parser)]
#[command(
    name = "opendub-cli",
    version,
    about = "OpenDub Video Studio CLI engine for media probing, dubbing sync, audio mixing, and subtitles"
)]
struct Cli {
    /// Custom path to ffmpeg binary
    #[arg(long, global = true)]
    ffmpeg: Option<PathBuf>,

    /// Custom path to ffprobe binary
    #[arg(long, global = true)]
    ffprobe: Option<PathBuf>,

    /// UI/diagnostic language (fa or en)
    #[arg(long, global = true, default_value = "en")]
    lang: CliLang,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliLang {
    Fa,
    En,
}

impl From<CliLang> for Language {
    fn from(v: CliLang) -> Self {
        match v {
            CliLang::Fa => Language::Fa,
            CliLang::En => Language::En,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliFormat {
    Mp4,
    Mkv,
    Webm,
}

impl From<CliFormat> for OutputFormat {
    fn from(v: CliFormat) -> Self {
        match v {
            CliFormat::Mp4 => OutputFormat::Mp4,
            CliFormat::Mkv => OutputFormat::Mkv,
            CliFormat::Webm => OutputFormat::Webm,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliAudioMode {
    Replace,
    Mix,
    Separate,
}

impl From<CliAudioMode> for AudioMode {
    fn from(v: CliAudioMode) -> Self {
        match v {
            CliAudioMode::Replace => AudioMode::Replace,
            CliAudioMode::Mix => AudioMode::Mix,
            CliAudioMode::Separate => AudioMode::SeparateTracks,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliTailPolicy {
    Silence,
    Original,
}

impl From<CliTailPolicy> for ShortDubTailPolicy {
    fn from(v: CliTailPolicy) -> Self {
        match v {
            CliTailPolicy::Silence => ShortDubTailPolicy::Silence,
            CliTailPolicy::Original => ShortDubTailPolicy::OriginalAudio,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliSubMode {
    None,
    Original,
    Translated,
    Bilingual,
}

impl From<CliSubMode> for SubtitleSourceMode {
    fn from(v: CliSubMode) -> Self {
        match v {
            CliSubMode::None => SubtitleSourceMode::None,
            CliSubMode::Original => SubtitleSourceMode::OriginalOnly,
            CliSubMode::Translated => SubtitleSourceMode::TranslatedOnly,
            CliSubMode::Bilingual => SubtitleSourceMode::Bilingual,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliSubEmbed {
    Soft,
    Hardcoded,
}

impl From<CliSubEmbed> for SubtitleEmbedMode {
    fn from(v: CliSubEmbed) -> Self {
        match v {
            CliSubEmbed::Soft => SubtitleEmbedMode::Soft,
            CliSubEmbed::Hardcoded => SubtitleEmbedMode::Hardcoded,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliQuality {
    Preserve,
    High,
    Balanced,
    Compact,
}

impl From<CliQuality> for QualityPreset {
    fn from(v: CliQuality) -> Self {
        match v {
            CliQuality::Preserve => QualityPreset::PreserveOriginal,
            CliQuality::High => QualityPreset::High,
            CliQuality::Balanced => QualityPreset::Balanced,
            CliQuality::Compact => QualityPreset::Compact,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliVideoCodec {
    Auto,
    H264,
    H265,
    Vp9,
    Av1,
}

impl From<CliVideoCodec> for VideoCodec {
    fn from(v: CliVideoCodec) -> Self {
        match v {
            CliVideoCodec::Auto => VideoCodec::AutoOrCopy,
            CliVideoCodec::H264 => VideoCodec::H264,
            CliVideoCodec::H265 => VideoCodec::H265,
            CliVideoCodec::Vp9 => VideoCodec::Vp9,
            CliVideoCodec::Av1 => VideoCodec::Av1,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliAudioCodec {
    Auto,
    Aac,
    Opus,
    Mp3,
    Flac,
}

impl From<CliAudioCodec> for AudioCodec {
    fn from(v: CliAudioCodec) -> Self {
        match v {
            CliAudioCodec::Auto => AudioCodec::Auto,
            CliAudioCodec::Aac => AudioCodec::Aac,
            CliAudioCodec::Opus => AudioCodec::Opus,
            CliAudioCodec::Mp3 => AudioCodec::Mp3,
            CliAudioCodec::Flac => AudioCodec::Flac,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliResolution {
    Original,
    P2160,
    P1080,
    P720,
    P480,
}

impl From<CliResolution> for TargetResolution {
    fn from(v: CliResolution) -> Self {
        match v {
            CliResolution::Original => TargetResolution::Original,
            CliResolution::P2160 => TargetResolution::P2160,
            CliResolution::P1080 => TargetResolution::P1080,
            CliResolution::P720 => TargetResolution::P720,
            CliResolution::P480 => TargetResolution::P480,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliSubPosition {
    Bottom,
    Middle,
    Top,
}

impl From<CliSubPosition> for SubtitlePosition {
    fn from(v: CliSubPosition) -> Self {
        match v {
            CliSubPosition::Bottom => SubtitlePosition::Bottom,
            CliSubPosition::Middle => SubtitlePosition::Middle,
            CliSubPosition::Top => SubtitlePosition::Top,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliSubBg {
    Outline,
    OpaqueBox,
    TranslucentBox,
}

impl From<CliSubBg> for SubtitleBackground {
    fn from(v: CliSubBg) -> Self {
        match v {
            CliSubBg::Outline => SubtitleBackground::OutlineOnly,
            CliSubBg::OpaqueBox => SubtitleBackground::OpaqueBox,
            CliSubBg::TranslucentBox => SubtitleBackground::TranslucentBox,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliBilingualOrder {
    TranslatedTop,
    OriginalTop,
}

impl From<CliBilingualOrder> for BilingualOrder {
    fn from(v: CliBilingualOrder) -> Self {
        match v {
            CliBilingualOrder::TranslatedTop => BilingualOrder::TranslatedTopOriginalBottom,
            CliBilingualOrder::OriginalTop => BilingualOrder::OriginalTopTranslatedBottom,
        }
    }
}

#[derive(Debug, Parser)]
struct JobArgs {
    #[arg(short, long)]
    video: PathBuf,

    #[arg(short, long)]
    dub: PathBuf,

    #[arg(short, long)]
    output: PathBuf,

    #[arg(long)]
    orig_audio: Option<PathBuf>,

    #[arg(long)]
    orig_audio_index: Option<usize>,

    #[arg(long)]
    no_orig_audio: bool,

    #[arg(long, default_value = "replace")]
    audio_mode: CliAudioMode,

    #[arg(long, default_value = "silence")]
    tail_policy: CliTailPolicy,

    #[arg(long, allow_hyphen_values = true, default_value_t = 0)]
    sync_offset_ms: i64,

    #[arg(long, default_value_t = 0.25)]
    orig_volume: f32,

    #[arg(long, default_value_t = 1.0)]
    dub_volume: f32,

    #[arg(long, default_value_t = 50)]
    fade_ms: u32,

    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    prevent_clipping: bool,

    #[arg(long, default_value_t = false)]
    loudnorm: bool,

    #[arg(long, default_value = "none")]
    sub_mode: CliSubMode,

    #[arg(long, default_value = "soft")]
    sub_embed: CliSubEmbed,

    #[arg(long)]
    sub_orig: Option<PathBuf>,

    #[arg(long)]
    sub_trans: Option<PathBuf>,

    #[arg(long)]
    sub_bilingual: Option<PathBuf>,

    #[arg(long, default_value = "Vazirmatn")]
    sub_font: String,

    #[arg(long, default_value_t = 26)]
    sub_size: u32,

    #[arg(long, default_value = "#FFFFFF")]
    sub_color: String,

    #[arg(long, default_value = "#FFD54F")]
    sub_secondary_color: String,

    #[arg(long, default_value = "#000000")]
    sub_back_color: String,

    #[arg(long, default_value = "translucent-box")]
    sub_bg: CliSubBg,

    #[arg(long, default_value = "bottom")]
    sub_pos: CliSubPosition,

    #[arg(long, default_value = "translated-top")]
    sub_order: CliBilingualOrder,

    #[arg(long, default_value = "mp4")]
    format: CliFormat,

    #[arg(long, default_value = "preserve")]
    quality: CliQuality,

    #[arg(long, default_value = "auto")]
    video_codec: CliVideoCodec,

    #[arg(long, default_value = "auto")]
    audio_codec: CliAudioCodec,

    #[arg(long, default_value = "original")]
    resolution: CliResolution,

    #[arg(long)]
    video_bitrate_kbps: Option<u32>,

    #[arg(long)]
    audio_bitrate_kbps: Option<u32>,

    #[arg(long)]
    sample_rate_hz: Option<u32>,

    #[arg(long)]
    json: bool,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Inspect media file streams, codecs, FPS, and timestamps via FFprobe
    Probe {
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Inspect an SRT/VTT/ASS subtitle file
    ProbeSub {
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// List detected fonts (Persian fonts prioritized)
    Fonts,
    /// Compute timeline sync and FFmpeg execution plan without running processing
    Plan(JobArgs),
    /// Execute full synchronization, mixing, subtitle composition, and output generation
    Run(JobArgs),
}

fn build_config(args: &JobArgs) -> JobConfig {
    let mut cfg = JobConfig::new(args.video.clone(), args.dub.clone(), args.output.clone());
    cfg.original_audio_source = if args.no_orig_audio {
        OriginalAudioSource::None
    } else if let Some(ref p) = args.orig_audio {
        OriginalAudioSource::External(p.clone())
    } else if let Some(idx) = args.orig_audio_index {
        OriginalAudioSource::EmbeddedIndex(idx)
    } else {
        OriginalAudioSource::AutoEmbedded
    };

    cfg.audio_mode = args.audio_mode.into();
    cfg.short_dub_tail_policy = args.tail_policy.into();
    cfg.sync_offset_ms = args.sync_offset_ms;
    cfg.mix_settings.original_volume = args.orig_volume;
    cfg.mix_settings.dub_volume = args.dub_volume;
    cfg.mix_settings.fade_ms = args.fade_ms;
    cfg.mix_settings.prevent_clipping = args.prevent_clipping;
    cfg.mix_settings.loudnorm = args.loudnorm;

    cfg.subtitle_source_mode = args.sub_mode.into();
    cfg.subtitle_embed_mode = args.sub_embed.into();
    cfg.original_subtitle_path = args.sub_orig.clone();
    cfg.translated_subtitle_path = args.sub_trans.clone();
    cfg.bilingual_subtitle_path = args.sub_bilingual.clone();

    cfg.subtitle_style.font_name = args.sub_font.clone();
    cfg.subtitle_style.font_size = args.sub_size;
    cfg.subtitle_style.primary_color = args.sub_color.clone();
    cfg.subtitle_style.secondary_color = args.sub_secondary_color.clone();
    cfg.subtitle_style.back_color = args.sub_back_color.clone();
    cfg.subtitle_style.background = args.sub_bg.into();
    cfg.subtitle_style.position = args.sub_pos.into();
    cfg.subtitle_style.bilingual_order = args.sub_order.into();

    cfg.output.format = args.format.into();
    cfg.output.quality_preset = args.quality.into();
    cfg.output.video_codec = args.video_codec.into();
    cfg.output.audio_codec = args.audio_codec.into();
    cfg.output.resolution = args.resolution.into();
    cfg.output.video_bitrate_kbps = args.video_bitrate_kbps;
    cfg.output.audio_bitrate_kbps = args.audio_bitrate_kbps;
    cfg.output.sample_rate_hz = args.sample_rate_hz;
    cfg
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let lang: Language = cli.lang.into();
    let overrides = ToolOverrides {
        ffmpeg_path: cli.ffmpeg,
        ffprobe_path: cli.ffprobe,
    };

    let engine = match OpenDubEngine::discover(&overrides) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("Error: {}", err.localized_message(lang));
            return ExitCode::FAILURE;
        }
    };

    match cli.command {
        Commands::Probe { path, json } => match engine.inspect_media(&path) {
            Ok(probe) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&probe).unwrap());
                } else {
                    println!("File: {}", probe.path.display());
                    println!(
                        "Format: {} | Duration: {} ms | Size: {} bytes",
                        probe.format_name, probe.format_duration_ms, probe.file_size_bytes
                    );
                    for v in &probe.video_streams {
                        println!(
                            "  Video #{}: {} {}x{} fps={} start={}ms dur={:?}ms",
                            v.stream_index,
                            v.codec_name,
                            v.width,
                            v.height,
                            v.effective_fps.format_ffmpeg(),
                            v.start_time_ms,
                            v.duration_ms
                        );
                    }
                    for a in &probe.audio_streams {
                        println!(
                            "  Audio #{} (a:{}): {} {}Hz {}ch lang={:?} start={}ms dur={:?}ms",
                            a.stream_index,
                            a.audio_ordinal,
                            a.codec_name,
                            a.sample_rate,
                            a.channels,
                            a.language,
                            a.start_time_ms,
                            a.duration_ms
                        );
                    }
                    for s in &probe.subtitle_streams {
                        println!(
                            "  Subtitle #{} (s:{}): {} lang={:?} title={:?}",
                            s.stream_index, s.subtitle_ordinal, s.codec_name, s.language, s.title
                        );
                    }
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Error: {}", err.localized_message(lang));
                ExitCode::FAILURE
            }
        },
        Commands::ProbeSub { path, json } => match probe_subtitle_file(&path) {
            Ok(info) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&info).unwrap());
                } else {
                    println!(
                        "Subtitle: {:?}, cues={}, first={:?}ms, last={:?}ms, rtl={}",
                        info.format,
                        info.cue_count,
                        info.first_cue_ms,
                        info.last_cue_ms,
                        info.has_rtl
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Error: {}", err.localized_message(lang));
                ExitCode::FAILURE
            }
        },
        Commands::Fonts => {
            for font in list_available_fonts() {
                println!("{font}");
            }
            ExitCode::SUCCESS
        }
        Commands::Plan(job_args) => {
            let cfg = build_config(&job_args);
            match engine.plan(&cfg) {
                Ok(plan) => {
                    if job_args.json {
                        println!("{}", serde_json::to_string_pretty(&plan.summary).unwrap());
                    } else {
                        let t = &plan.summary.timeline;
                        println!(
                            "Video duration: {} ms | Dub duration: {} ms",
                            t.video_duration_ms, t.dub_duration_ms
                        );
                        println!(
                            "Final duration: {} ms | Black tail: {} ms | Dub silence pad: {} ms",
                            t.final_duration_ms, t.black_tail_ms, t.dub_silence_pad_ms
                        );
                        match &plan.summary.video_mode {
                            VideoProcessingMode::StreamCopy { codec } => {
                                println!("Video mode: StreamCopy ({codec})");
                            }
                            VideoProcessingMode::Reencode {
                                target_codec,
                                target_width,
                                target_height,
                                reasons,
                            } => {
                                println!(
                                    "Video mode: Reencode -> {target_codec} ({target_width}x{target_height}), reasons: {reasons:?}"
                                );
                            }
                        }
                        for adv in &plan.summary.advisories {
                            println!("Advisory [{}]: {}", adv.code, adv.message_en);
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("Error: {}", err.localized_message(lang));
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Run(job_args) => {
            let cfg = build_config(&job_args);
            let cancel = CancelToken::new();
            let mut last_pct_printed = -10i32;

            match engine.run(&cfg, &cancel, |prog| {
                if !job_args.json {
                    let pct_i = prog.percentage.round() as i32;
                    if pct_i >= last_pct_printed + 10 || pct_i == 100 {
                        last_pct_printed = pct_i;
                        eprintln!(
                            "[{}] {:.1}% | elapsed={}ms | speed={:?}x | bytes={}",
                            prog.stage.label(lang),
                            prog.percentage,
                            prog.elapsed_ms,
                            prog.speed_x,
                            prog.output_bytes
                        );
                    }
                }
            }) {
                Ok(report) => {
                    if job_args.json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "Success: {} ({} bytes) | actual_dur={:?}ms | black_tail={}ms | copy={}",
                            report.output_path.display(),
                            report.output_bytes,
                            report.actual_duration_ms,
                            report.black_tail_ms,
                            report.video_stream_copied
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("Error: {}", err.localized_message(lang));
                    ExitCode::FAILURE
                }
            }
        }
    }
}
