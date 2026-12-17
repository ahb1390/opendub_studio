use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::probe::{MediaProbe, probe_media};
use crate::subtitle::{
    SubtitleFileFormat, detect_format, escape_ffmpeg_filter_path, generate_ass_script,
    generate_bilingual_srt, parse_subtitle_file,
};
use crate::timeline::{TimelineInputs, TimelinePlan, compute_timeline, ms_to_ffmpeg_seconds};
use crate::tools::{FfmpegCapabilities, MediaTools};
use crate::types::{
    AudioCodec, AudioMode, JobConfig, Language, OriginalAudioSource, OutputFormat, QualityPreset,
    ShortDubTailPolicy, SubtitleEmbedMode, SubtitleSourceMode, TargetResolution, VideoCodec,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReencodeReason {
    BlackTailRequired,
    HardcodedSubtitles,
    ResolutionChanged,
    VideoCodecChanged,
    QualityPresetSelected,
    BitrateSpecified,
    ContainerIncompatibleWithSourceCodec,
}

impl ReencodeReason {
    pub fn label(&self, lang: Language) -> &'static str {
        match (lang, self) {
            (Language::Fa, ReencodeReason::BlackTailRequired) => {
                "افزودن صفحه سیاه انتهایی برای پوشش کامل صدای دوبله"
            }
            (Language::En, ReencodeReason::BlackTailRequired) => {
                "Appending black tail screen to match longer dubbed audio"
            }
            (Language::Fa, ReencodeReason::HardcodedSubtitles) => {
                "چسباندن دائمی زیرنویس روی تصویر (Hardcoded)"
            }
            (Language::En, ReencodeReason::HardcodedSubtitles) => {
                "Burning hardcoded subtitles onto video frames"
            }
            (Language::Fa, ReencodeReason::ResolutionChanged) => "تغییر رزولوشن خروجی",
            (Language::En, ReencodeReason::ResolutionChanged) => "Changing output video resolution",
            (Language::Fa, ReencodeReason::VideoCodecChanged) => "تغییر کدک تصویر خروجی",
            (Language::En, ReencodeReason::VideoCodecChanged) => "Changing output video codec",
            (Language::Fa, ReencodeReason::QualityPresetSelected) => {
                "اعمال پروفایل کیفیت رمزگذاری مجدد"
            }
            (Language::En, ReencodeReason::QualityPresetSelected) => {
                "Applying re-encoding quality preset"
            }
            (Language::Fa, ReencodeReason::BitrateSpecified) => "اعمال بیت‌ریت تصویر سفارشی",
            (Language::En, ReencodeReason::BitrateSpecified) => "Applying custom video bitrate",
            (Language::Fa, ReencodeReason::ContainerIncompatibleWithSourceCodec) => {
                "ناسازگاری کدک ویدیوی ورودی با فرمت کانتینر خروجی"
            }
            (Language::En, ReencodeReason::ContainerIncompatibleWithSourceCodec) => {
                "Source video codec is incompatible with selected output container"
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoProcessingMode {
    StreamCopy {
        codec: String,
    },
    Reencode {
        reasons: Vec<ReencodeReason>,
        target_codec: String,
        target_width: u32,
        target_height: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanAdvisory {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

#[derive(Debug, Clone)]
pub enum TempArtifactSpec {
    AssFile {
        filename: String,
        contents: String,
    },
    SoftSubtitleFile {
        filename: String,
        contents: String,
        language: String,
        title: String,
        is_ass: bool,
    },
}

#[derive(Debug, Clone)]
pub struct PlannedSubtitleInput {
    pub path: Option<PathBuf>,
    pub temp_artifact_index: Option<usize>,
    pub language: String,
    pub title: String,
    pub is_ass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionPlanSummary {
    pub timeline: TimelinePlan,
    pub video_mode: VideoProcessingMode,
    pub target_audio_codec: String,
    pub target_sample_rate: u32,
    pub advisories: Vec<PlanAdvisory>,
    pub estimated_required_disk_bytes: u64,
    pub video_probe: MediaProbe,
    pub dub_probe: MediaProbe,
    pub orig_probe: Option<MediaProbe>,
}

#[derive(Debug, Clone)]
pub struct ExecutionPlan {
    pub summary: ExecutionPlanSummary,
    pub capabilities: FfmpegCapabilities,
    pub orig_input_path: Option<PathBuf>,
    pub embedded_orig_ordinal: Option<usize>,
    pub hardcoded_ass_artifact_index: Option<usize>,
    pub soft_subtitles: Vec<PlannedSubtitleInput>,
    pub temp_artifacts: Vec<TempArtifactSpec>,
}

/// Inspects inputs via FFprobe and constructs a deterministic execution plan.
pub fn build_execution_plan(
    tools: &MediaTools,
    config: &JobConfig,
) -> Result<ExecutionPlan, EngineError> {
    if !config.video_path.is_file() {
        return Err(EngineError::InputNotFound(config.video_path.clone()));
    }
    if !config.dub_audio_path.is_file() {
        return Err(EngineError::InputNotFound(config.dub_audio_path.clone()));
    }

    let video_probe = probe_media(tools, &config.video_path)?;
    let video_stream = video_probe
        .primary_video()
        .ok_or_else(|| EngineError::NoVideoStream(config.video_path.clone()))?
        .clone();

    let dub_probe = probe_media(tools, &config.dub_audio_path)?;
    let dub_stream = dub_probe
        .primary_audio()
        .ok_or_else(|| EngineError::ProbeFailed {
            path: config.dub_audio_path.clone(),
            detail: "No audio stream found in dubbed audio file".to_string(),
        })?;
    let dub_duration_ms = dub_probe.audio_duration_ms(0);

    // Resolve original audio source.
    let (
        orig_probe_opt,
        orig_input_path,
        embedded_orig_ordinal,
        orig_audio_timing,
        orig_is_embedded,
    ) = match &config.original_audio_source {
        OriginalAudioSource::AutoEmbedded => {
            if let Some(a) = video_probe.primary_audio() {
                let dur = video_probe.audio_duration_ms(0);
                (None, None, Some(0usize), Some((dur, a.start_time_ms)), true)
            } else {
                (None, None, None, None, false)
            }
        }
        OriginalAudioSource::EmbeddedIndex(idx) => {
            if let Some(a) = video_probe.audio_streams.get(*idx) {
                let dur = video_probe.audio_duration_ms(*idx);
                (None, None, Some(*idx), Some((dur, a.start_time_ms)), true)
            } else {
                return Err(EngineError::InvalidConfig(format!(
                    "Embedded audio track index {} does not exist in video",
                    idx
                )));
            }
        }
        OriginalAudioSource::External(path) => {
            if !path.is_file() {
                return Err(EngineError::InputNotFound(path.clone()));
            }
            let p = probe_media(tools, path)?;
            let a = p.primary_audio().ok_or_else(|| EngineError::ProbeFailed {
                path: path.clone(),
                detail: "No audio stream found in external original audio file".to_string(),
            })?;
            let dur = p.audio_duration_ms(0);
            let timing = Some((dur, a.start_time_ms));
            (Some(p), Some(path.clone()), None, timing, false)
        }
        OriginalAudioSource::None => (None, None, None, None, false),
    };

    if matches!(
        config.audio_mode,
        AudioMode::Mix | AudioMode::SeparateTracks
    ) && orig_audio_timing.is_none()
    {
        return Err(EngineError::NoOriginalAudioAvailable);
    }

    let timeline = compute_timeline(&TimelineInputs {
        video_duration_ms: video_probe.video_duration_ms(),
        video_start_ms: video_stream.start_time_ms,
        dub_duration_ms,
        dub_start_ms: dub_stream.start_time_ms,
        orig_audio: orig_audio_timing,
        orig_audio_is_embedded: orig_is_embedded,
        audio_mode: config.audio_mode,
        short_dub_tail_policy: config.short_dub_tail_policy,
        user_sync_offset_ms: config.sync_offset_ms,
    })?;

    let mut advisories = Vec::new();
    let has_subtitles = config.subtitle_source_mode != SubtitleSourceMode::None;
    let needs_hardcoded_sub =
        has_subtitles && config.subtitle_embed_mode == SubtitleEmbedMode::Hardcoded;

    if needs_hardcoded_sub && !tools.capabilities.has_libass {
        return Err(EngineError::UnsupportedCombination(
            "Active FFmpeg binary lacks libass ('ass'/'subtitles' filter) for hardcoded subtitles"
                .to_string(),
        ));
    }

    let (target_width, target_height) = resolve_target_dimensions(
        video_stream.width,
        video_stream.height,
        config.output.resolution,
    );

    let mut reencode_reasons = Vec::new();
    if timeline.black_tail_ms > 0 {
        reencode_reasons.push(ReencodeReason::BlackTailRequired);
    }
    if needs_hardcoded_sub {
        reencode_reasons.push(ReencodeReason::HardcodedSubtitles);
    }
    if config.output.resolution != TargetResolution::Original {
        reencode_reasons.push(ReencodeReason::ResolutionChanged);
    }
    if config.output.video_codec != VideoCodec::AutoOrCopy {
        let same_as_source = matches!(
            (&config.output.video_codec, video_stream.codec_name.as_str()),
            (VideoCodec::H264, "h264")
                | (VideoCodec::H265, "hevc" | "h265")
                | (VideoCodec::Vp9, "vp9")
                | (VideoCodec::Av1, "av1")
        );
        if !same_as_source || config.output.quality_preset != QualityPreset::PreserveOriginal {
            reencode_reasons.push(ReencodeReason::VideoCodecChanged);
        }
    }
    if config.output.quality_preset != QualityPreset::PreserveOriginal {
        reencode_reasons.push(ReencodeReason::QualityPresetSelected);
    }
    if config.output.video_bitrate_kbps.is_some() {
        reencode_reasons.push(ReencodeReason::BitrateSpecified);
    }
    if !config
        .output
        .format
        .supports_video_codec(&video_stream.codec_name)
    {
        reencode_reasons.push(ReencodeReason::ContainerIncompatibleWithSourceCodec);
    }

    let video_mode = if reencode_reasons.is_empty() {
        VideoProcessingMode::StreamCopy {
            codec: video_stream.codec_name.clone(),
        }
    } else {
        let target_codec = select_video_encoder(tools, config)?;
        VideoProcessingMode::Reencode {
            reasons: reencode_reasons,
            target_codec,
            target_width,
            target_height,
        }
    };

    let target_audio_codec = select_audio_encoder(tools, config)?;
    let target_sample_rate = resolve_sample_rate(
        &target_audio_codec,
        config.output.sample_rate_hz,
        dub_stream.sample_rate,
    );

    // Format / multi-track advisories.
    if config.audio_mode == AudioMode::SeparateTracks {
        match config.output.format {
            OutputFormat::Webm => advisories.push(PlanAdvisory {
                code: "webm_multi_audio".to_string(),
                message_fa: "فرمت WebM در بسیاری از پخش‌کننده‌ها برای چند ترک صوتی مستقل محدودیت دارد؛ برای چند ترک صوتی، MKV یا MP4 توصیه می‌شود.".to_string(),
                message_en: "Many players have limited support for multiple independent audio tracks in WebM; MKV or MP4 is recommended.".to_string(),
            }),
            OutputFormat::Mp4 => advisories.push(PlanAdvisory {
                code: "mp4_multi_audio_player_note".to_string(),
                message_fa: "فرمت MP4 چند ترک صوتی را ذخیره می‌کند؛ در پخش‌کننده‌های دسکتاپ مانند VLC و mpv قابل انتخاب است اما برخی پخش‌کننده‌های ساده یا مرورگرها فقط ترک اول را پخش می‌کنند. برای سازگاری کامل چندترکی، MKV بهترین گزینه است.".to_string(),
                message_en: "MP4 supports multiple audio tracks in desktop players like VLC/mpv, though some browsers or basic TVs play only the first track. MKV offers widest multi-track compatibility.".to_string(),
            }),
            OutputFormat::Mkv => {}
        }
    }

    // Build subtitle plans & temp artifacts.
    let mut temp_artifacts = Vec::new();
    let mut hardcoded_ass_artifact_index = None;
    let mut soft_subtitles = Vec::new();

    if has_subtitles {
        match config.subtitle_embed_mode {
            SubtitleEmbedMode::Hardcoded => {
                let ass_text = build_hardcoded_ass(config, target_width, target_height)?;
                let idx = temp_artifacts.len();
                temp_artifacts.push(TempArtifactSpec::AssFile {
                    filename: "opendub_subtitles.ass".to_string(),
                    contents: ass_text,
                });
                hardcoded_ass_artifact_index = Some(idx);
            }
            SubtitleEmbedMode::Soft => {
                plan_soft_subtitles(config, &mut temp_artifacts, &mut soft_subtitles)?;
                if config.output.format == OutputFormat::Mp4 {
                    advisories.push(PlanAdvisory {
                        code: "mp4_mov_text".to_string(),
                        message_fa: "در خروجی MP4 زیرنویس نرم با کدک mov_text ذخیره می‌شود؛ در پخش‌کننده‌های قدیمی‌تر یا برخی تلویزیون‌ها ممکن است نمایش زیرنویس فارسی یا دوزبانه در MKV دقیق‌تر باشد.".to_string(),
                        message_en: "MP4 uses mov_text for soft subtitles; MKV provides fuller styling and RTL player compatibility.".to_string(),
                    });
                } else if config.output.format == OutputFormat::Webm {
                    advisories.push(PlanAdvisory {
                        code: "webm_webvtt".to_string(),
                        message_fa: "در فرمت WebM زیرنویس نرم به فرمت WebVTT تبدیل می‌شود."
                            .to_string(),
                        message_en: "WebM soft subtitles are stored as WebVTT.".to_string(),
                    });
                }
            }
        }
    }

    // Estimate required disk space conservatively (inputs + output margin).
    let base_bytes = video_probe
        .file_size_bytes
        .saturating_add(dub_probe.file_size_bytes)
        .max(10 * 1024 * 1024);
    let multiplier = match &video_mode {
        VideoProcessingMode::StreamCopy { .. } => 2,
        VideoProcessingMode::Reencode { .. } => 3,
    };
    let estimated_required_disk_bytes = base_bytes.saturating_mul(multiplier);

    Ok(ExecutionPlan {
        summary: ExecutionPlanSummary {
            timeline,
            video_mode,
            target_audio_codec,
            target_sample_rate,
            advisories,
            estimated_required_disk_bytes,
            video_probe,
            dub_probe,
            orig_probe: orig_probe_opt,
        },
        capabilities: tools.capabilities.clone(),
        orig_input_path,
        embedded_orig_ordinal,
        hardcoded_ass_artifact_index,
        soft_subtitles,
        temp_artifacts,
    })
}

impl ExecutionPlan {
    /// Generates exact FFmpeg CLI argument vector given materialized temp paths and temp output file path.
    pub fn build_ffmpeg_args(
        &self,
        config: &JobConfig,
        temp_artifact_paths: &[PathBuf],
        temp_output_path: &Path,
    ) -> Result<Vec<String>, EngineError> {
        let mut args: Vec<String> = vec![
            "-y".into(),
            "-hide_banner".into(),
            "-nostdin".into(),
            "-fflags".into(),
            "+genpts".into(),
            "-i".into(),
            config.video_path.to_string_lossy().to_string(),
            "-i".into(),
            config.dub_audio_path.to_string_lossy().to_string(),
        ];

        let mut next_input_idx = 2usize;
        let orig_audio_input_spec = if let Some(ext_orig) = &self.orig_input_path {
            let idx = next_input_idx;
            next_input_idx += 1;
            args.push("-i".into());
            args.push(ext_orig.to_string_lossy().to_string());
            Some(format!("{idx}:a:0"))
        } else {
            self.embedded_orig_ordinal.map(|ord| format!("0:a:{ord}"))
        };

        // Soft subtitle inputs.
        let mut soft_sub_input_indices = Vec::new();
        for sub in &self.soft_subtitles {
            let path = if let Some(temp_idx) = sub.temp_artifact_index {
                temp_artifact_paths.get(temp_idx).ok_or_else(|| {
                    EngineError::InvalidConfig("Missing materialized temp subtitle".into())
                })?
            } else if let Some(p) = &sub.path {
                p
            } else {
                continue;
            };
            let idx = next_input_idx;
            next_input_idx += 1;
            args.push("-i".into());
            args.push(path.to_string_lossy().to_string());
            soft_sub_input_indices.push((idx, sub));
        }

        let mut filter_chains: Vec<String> = Vec::new();
        let timeline = &self.summary.timeline;
        let video_stream = self
            .summary
            .video_probe
            .primary_video()
            .ok_or_else(|| EngineError::NoVideoStream(config.video_path.clone()))?;

        // Build video filter graph if re-encoding.
        let video_map_target: String = match &self.summary.video_mode {
            VideoProcessingMode::StreamCopy { .. } => "0:v:0".to_string(),
            VideoProcessingMode::Reencode {
                target_width,
                target_height,
                ..
            } => {
                let fps_str = video_stream.effective_fps.format_ffmpeg();
                let sar = &video_stream.sample_aspect_ratio;
                let needs_scale =
                    *target_width != video_stream.width || *target_height != video_stream.height;

                let mut v_chain = "[0:v:0]".to_string();
                let mut ops: Vec<String> = Vec::new();
                if timeline.black_tail_ms > 0 {
                    ops.push(format!("fps={fps_str}"));
                }
                if needs_scale {
                    ops.push(format!(
                        "scale={target_width}:{target_height}:force_original_aspect_ratio=decrease"
                    ));
                    ops.push(format!(
                        "pad={target_width}:{target_height}:(ow-iw)/2:(oh-ih)/2:color=black"
                    ));
                }
                ops.push(format!("setsar={sar}"));
                ops.push("format=yuv420p".to_string());
                ops.push("setpts=PTS-STARTPTS".to_string());

                if timeline.black_tail_ms > 0 {
                    v_chain.push_str(&ops.join(","));
                    v_chain.push_str("[vmain]");
                    filter_chains.push(v_chain);

                    let black_dur_s = ms_to_ffmpeg_seconds(timeline.black_tail_ms);
                    filter_chains.push(format!(
                        "color=c=black:s={target_width}x{target_height}:r={fps_str}:d={black_dur_s},setsar={sar},format=yuv420p[vblack]"
                    ));

                    let concat_out = if self.hardcoded_ass_artifact_index.is_some() {
                        "[vconcat]"
                    } else {
                        "[vout]"
                    };
                    filter_chains.push(format!("[vmain][vblack]concat=n=2:v=1:a=0{concat_out}"));

                    if let Some(ass_idx) = self.hardcoded_ass_artifact_index {
                        let ass_path = &temp_artifact_paths[ass_idx];
                        let esc = escape_ffmpeg_filter_path(ass_path);
                        filter_chains.push(format!("[vconcat]ass='{esc}'[vout]"));
                    }
                } else {
                    if let Some(ass_idx) = self.hardcoded_ass_artifact_index {
                        let ass_path = &temp_artifact_paths[ass_idx];
                        let esc = escape_ffmpeg_filter_path(ass_path);
                        ops.push(format!("ass='{esc}'"));
                    }
                    v_chain.push_str(&ops.join(","));
                    v_chain.push_str("[vout]");
                    filter_chains.push(v_chain);
                }

                "[vout]".to_string()
            }
        };

        // Build audio filter graph.
        let sr = self.summary.target_sample_rate;
        let final_dur_s = ms_to_ffmpeg_seconds(timeline.final_duration_ms);
        let dub_channels = self
            .summary
            .dub_probe
            .primary_audio()
            .map(|a| a.channels)
            .unwrap_or(2);
        let orig_channels = self
            .summary
            .orig_probe
            .as_ref()
            .and_then(|p| p.primary_audio())
            .or_else(|| {
                self.embedded_orig_ordinal
                    .and_then(|i| self.summary.video_probe.audio_streams.get(i))
            })
            .map(|a| a.channels)
            .unwrap_or(2);

        let mix_layout = if dub_channels <= 1 && orig_channels <= 1 {
            "mono"
        } else {
            "stereo"
        };

        let mut dub_ops = vec![
            format!("aresample={sr}"),
            "asetpts=PTS-STARTPTS".to_string(),
        ];
        if timeline.dub_trim_start_ms > 0 {
            let trim_s = ms_to_ffmpeg_seconds(timeline.dub_trim_start_ms);
            dub_ops.push(format!("atrim=start={trim_s}"));
            dub_ops.push("asetpts=PTS-STARTPTS".to_string());
        }

        if config.audio_mode == AudioMode::Mix {
            dub_ops.push(format!("aformat=channel_layouts={mix_layout}"));
            if config.mix_settings.fade_ms > 0 {
                let effective_dub_len_ms = timeline
                    .dub_duration_ms
                    .saturating_sub(timeline.dub_trim_start_ms);
                let fade_s = ms_to_ffmpeg_seconds(config.mix_settings.fade_ms as u64);
                if effective_dub_len_ms > (config.mix_settings.fade_ms as u64) * 2 {
                    let fade_out_start_s = ms_to_ffmpeg_seconds(
                        effective_dub_len_ms - config.mix_settings.fade_ms as u64,
                    );
                    dub_ops.push(format!("afade=t=in:st=0:d={fade_s}"));
                    dub_ops.push(format!("afade=t=out:st={fade_out_start_s}:d={fade_s}"));
                }
            }
            if (config.mix_settings.dub_volume - 1.0).abs() > 0.001 {
                dub_ops.push(format!(
                    "volume={:.4}",
                    config.mix_settings.dub_volume.clamp(0.0, 4.0)
                ));
            }
        }

        if timeline.dub_delay_ms > 0 {
            dub_ops.push(format!("adelay=delays={}:all=1", timeline.dub_delay_ms));
        }

        if timeline.dub_silence_pad_ms > 0 {
            dub_ops.push(format!("apad=whole_dur={final_dur_s}"));
        }

        let audio_map_targets: Vec<String>;
        match config.audio_mode {
            AudioMode::Replace => {
                let use_orig_tail = config.short_dub_tail_policy
                    == ShortDubTailPolicy::OriginalAudio
                    && timeline.dub_silence_pad_ms > 0
                    && orig_audio_input_spec.is_some()
                    && timeline.orig_end_ms > timeline.dub_end_ms;

                if use_orig_tail {
                    dub_ops.push(format!("aformat=channel_layouts={mix_layout}"));
                    filter_chains.push(format!("[1:a:0]{}[adub_base]", dub_ops.join(",")));

                    let orig_spec = orig_audio_input_spec.as_ref().unwrap();
                    let mut orig_ops = vec![
                        format!("aresample={sr}"),
                        format!("aformat=channel_layouts={mix_layout}"),
                        "asetpts=PTS-STARTPTS".to_string(),
                    ];
                    if timeline.orig_trim_start_ms > 0 {
                        orig_ops.push(format!(
                            "atrim=start={}",
                            ms_to_ffmpeg_seconds(timeline.orig_trim_start_ms)
                        ));
                        orig_ops.push("asetpts=PTS-STARTPTS".to_string());
                    }
                    if timeline.orig_delay_ms > 0 {
                        orig_ops.push(format!("adelay=delays={}:all=1", timeline.orig_delay_ms));
                    }
                    let dub_end_s = ms_to_ffmpeg_seconds(timeline.dub_end_ms);
                    orig_ops.push(format!("volume=0:enable='lt(t,{dub_end_s})'"));
                    orig_ops.push(format!("afade=t=in:st={dub_end_s}:d=0.150"));
                    orig_ops.push(format!("atrim=end={final_dur_s}"));
                    orig_ops.push(format!("apad=whole_dur={final_dur_s}"));
                    filter_chains.push(format!("[{orig_spec}]{}[aorig_tail]", orig_ops.join(",")));

                    let mut mix_chain =
                        "[adub_base][aorig_tail]amix=inputs=2:duration=longest:dropout_transition=0:normalize=0"
                            .to_string();
                    if self.capabilities.has_alimiter {
                        mix_chain.push_str(
                            ",alimiter=level_in=1:level_out=1:limit=0.95:attack=5:release=50",
                        );
                    }
                    mix_chain.push_str("[aout0]");
                    filter_chains.push(mix_chain);
                    audio_map_targets = vec!["[aout0]".to_string()];
                } else {
                    filter_chains.push(format!("[1:a:0]{}[aout0]", dub_ops.join(",")));
                    audio_map_targets = vec!["[aout0]".to_string()];
                }
            }
            AudioMode::Mix => {
                filter_chains.push(format!("[1:a:0]{}[adub_mix]", dub_ops.join(",")));

                let orig_spec = orig_audio_input_spec
                    .as_ref()
                    .ok_or(EngineError::NoOriginalAudioAvailable)?;
                let mut orig_ops = vec![
                    format!("aresample={sr}"),
                    format!("aformat=channel_layouts={mix_layout}"),
                    "asetpts=PTS-STARTPTS".to_string(),
                ];
                if timeline.orig_trim_start_ms > 0 {
                    orig_ops.push(format!(
                        "atrim=start={}",
                        ms_to_ffmpeg_seconds(timeline.orig_trim_start_ms)
                    ));
                    orig_ops.push("asetpts=PTS-STARTPTS".to_string());
                }
                if config.mix_settings.fade_ms > 0 {
                    let eff_orig_ms = timeline
                        .orig_audio_duration_ms
                        .saturating_sub(timeline.orig_trim_start_ms);
                    let fade_s = ms_to_ffmpeg_seconds(config.mix_settings.fade_ms as u64);
                    if eff_orig_ms > (config.mix_settings.fade_ms as u64) * 2 {
                        let fade_out_st =
                            ms_to_ffmpeg_seconds(eff_orig_ms - config.mix_settings.fade_ms as u64);
                        orig_ops.push(format!("afade=t=in:st=0:d={fade_s}"));
                        orig_ops.push(format!("afade=t=out:st={fade_out_st}:d={fade_s}"));
                    }
                }
                if (config.mix_settings.original_volume - 1.0).abs() > 0.001 {
                    orig_ops.push(format!(
                        "volume={:.4}",
                        config.mix_settings.original_volume.clamp(0.0, 4.0)
                    ));
                }
                if timeline.orig_delay_ms > 0 {
                    orig_ops.push(format!("adelay=delays={}:all=1", timeline.orig_delay_ms));
                }
                if timeline.orig_silence_pad_ms > 0 {
                    orig_ops.push(format!("apad=whole_dur={final_dur_s}"));
                }
                filter_chains.push(format!("[{orig_spec}]{}[aorig_mix]", orig_ops.join(",")));

                let mut post_mix =
                    "[adub_mix][aorig_mix]amix=inputs=2:duration=longest:dropout_transition=0:normalize=0"
                        .to_string();
                if config.mix_settings.prevent_clipping && self.capabilities.has_alimiter {
                    post_mix.push_str(
                        ",alimiter=level_in=1:level_out=1:limit=0.95:attack=5:release=50",
                    );
                }
                if config.mix_settings.loudnorm && self.capabilities.has_loudnorm {
                    post_mix.push_str(",loudnorm");
                }
                post_mix.push_str("[aout0]");
                filter_chains.push(post_mix);
                audio_map_targets = vec!["[aout0]".to_string()];
            }
            AudioMode::SeparateTracks => {
                filter_chains.push(format!("[1:a:0]{}[aout0]", dub_ops.join(",")));

                let orig_spec = orig_audio_input_spec
                    .as_ref()
                    .ok_or(EngineError::NoOriginalAudioAvailable)?;
                let mut orig_ops = vec![
                    format!("aresample={sr}"),
                    "asetpts=PTS-STARTPTS".to_string(),
                ];
                if timeline.orig_trim_start_ms > 0 {
                    orig_ops.push(format!(
                        "atrim=start={}",
                        ms_to_ffmpeg_seconds(timeline.orig_trim_start_ms)
                    ));
                    orig_ops.push("asetpts=PTS-STARTPTS".to_string());
                }
                if timeline.orig_delay_ms > 0 {
                    orig_ops.push(format!("adelay=delays={}:all=1", timeline.orig_delay_ms));
                }
                if timeline.orig_silence_pad_ms > 0 {
                    orig_ops.push(format!("apad=whole_dur={final_dur_s}"));
                }
                filter_chains.push(format!("[{orig_spec}]{}[aout1]", orig_ops.join(",")));
                audio_map_targets = vec!["[aout0]".to_string(), "[aout1]".to_string()];
            }
        }

        if !filter_chains.is_empty() {
            args.push("-filter_complex".into());
            args.push(filter_chains.join(";"));
        }

        // Map video and audio streams.
        args.push("-map".into());
        args.push(video_map_target);
        for a_target in &audio_map_targets {
            args.push("-map".into());
            args.push(a_target.clone());
        }
        for (sub_in_idx, _) in &soft_sub_input_indices {
            args.push("-map".into());
            args.push(format!("{sub_in_idx}:0"));
        }

        // Video encoder args.
        match &self.summary.video_mode {
            VideoProcessingMode::StreamCopy { .. } => {
                args.push("-c:v".into());
                args.push("copy".into());
            }
            VideoProcessingMode::Reencode { target_codec, .. } => {
                args.push("-c:v".into());
                args.push(target_codec.clone());
                append_video_quality_args(&mut args, target_codec, config);
            }
        }

        // Audio encoder args.
        let a_codec = &self.summary.target_audio_codec;
        args.push("-c:a".into());
        args.push(a_codec.clone());
        if a_codec != "copy" {
            let a_bitrate = config
                .output
                .audio_bitrate_kbps
                .unwrap_or(match a_codec.as_str() {
                    "libopus" => 128,
                    "libmp3lame" => 192,
                    _ => 192,
                });
            if a_codec != "flac" {
                args.push("-b:a".into());
                args.push(format!("{a_bitrate}k"));
            }
            args.push("-ar".into());
            args.push(sr.to_string());
        }

        // Audio track metadata & dispositions.
        args.push("-metadata:s:a:0".into());
        args.push(format!("language={}", config.dub_language_tag));
        args.push("-metadata:s:a:0".into());
        args.push("title=Dubbed".into());
        args.push("-disposition:a:0".into());
        args.push("default".into());
        if audio_map_targets.len() > 1 {
            args.push("-metadata:s:a:1".into());
            args.push(format!("language={}", config.original_language_tag));
            args.push("-metadata:s:a:1".into());
            args.push("title=Original".into());
            args.push("-disposition:a:1".into());
            args.push("0".into());
        }

        // Soft subtitle codecs and metadata.
        if !soft_sub_input_indices.is_empty() {
            for (out_sub_idx, (_, sub)) in soft_sub_input_indices.iter().enumerate() {
                let sub_codec = match config.output.format {
                    OutputFormat::Mp4 => "mov_text",
                    OutputFormat::Mkv => {
                        if sub.is_ass {
                            "ass"
                        } else {
                            "srt"
                        }
                    }
                    OutputFormat::Webm => "webvtt",
                };
                args.push(format!("-c:s:{out_sub_idx}"));
                args.push(sub_codec.into());
                args.push(format!("-metadata:s:s:{out_sub_idx}"));
                args.push(format!("language={}", sub.language));
                args.push(format!("-metadata:s:s:{out_sub_idx}"));
                args.push(format!("title={}", sub.title));
                args.push(format!("-disposition:s:{out_sub_idx}"));
                args.push(if out_sub_idx == 0 { "default" } else { "0" }.into());
            }
        }

        // Container format & faststart.
        match config.output.format {
            OutputFormat::Mp4 => {
                args.push("-movflags".into());
                args.push("+faststart".into());
                args.push("-f".into());
                args.push("mp4".into());
            }
            OutputFormat::Mkv => {
                args.push("-f".into());
                args.push("matroska".into());
            }
            OutputFormat::Webm => {
                args.push("-f".into());
                args.push("webm".into());
            }
        }

        // Machine-readable progress output on stdout.
        args.push("-progress".into());
        args.push("pipe:1".into());
        args.push("-nostats".into());
        args.push(temp_output_path.to_string_lossy().to_string());

        Ok(args)
    }
}

fn resolve_target_dimensions(orig_w: u32, orig_h: u32, res: TargetResolution) -> (u32, u32) {
    let make_even = |v: u32| (v.max(2) / 2) * 2;
    let scale_for_height = |target_h: u32| {
        if orig_h == 0 {
            return (make_even(1280), make_even(target_h));
        }
        let w = ((orig_w as f64) * (target_h as f64) / (orig_h as f64)).round() as u32;
        (make_even(w), make_even(target_h))
    };

    match res {
        TargetResolution::Original => (make_even(orig_w), make_even(orig_h)),
        TargetResolution::P2160 => scale_for_height(2160),
        TargetResolution::P1080 => scale_for_height(1080),
        TargetResolution::P720 => scale_for_height(720),
        TargetResolution::P480 => scale_for_height(480),
        TargetResolution::Custom { width, height } => (make_even(width), make_even(height)),
    }
}

fn select_video_encoder(tools: &MediaTools, config: &JobConfig) -> Result<String, EngineError> {
    let caps = &tools.capabilities;
    let chosen = match (config.output.format, config.output.video_codec) {
        (OutputFormat::Webm, VideoCodec::AutoOrCopy | VideoCodec::Vp9) => {
            if caps.has_libvpx_vp9 {
                "libvpx-vp9"
            } else if caps.has_libsvtav1 {
                "libsvtav1"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libvpx-vp9 and libsvtav1 encoders for WebM".into(),
                ));
            }
        }
        (OutputFormat::Webm, VideoCodec::Av1) => {
            if caps.has_libsvtav1 {
                "libsvtav1"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libsvtav1 encoder".into(),
                ));
            }
        }
        (OutputFormat::Webm, VideoCodec::H264 | VideoCodec::H265) => {
            return Err(EngineError::UnsupportedCombination(
                "WebM container does not support H.264/H.265; choose VP9, AV1, or Auto".into(),
            ));
        }
        (_, VideoCodec::AutoOrCopy | VideoCodec::H264) => {
            if caps.has_libx264 {
                "libx264"
            } else if caps.has_libvpx_vp9 {
                "libvpx-vp9"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libx264 encoder".into(),
                ));
            }
        }
        (_, VideoCodec::H265) => {
            if caps.has_libx265 {
                "libx265"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libx265 encoder".into(),
                ));
            }
        }
        (_, VideoCodec::Vp9) => {
            if caps.has_libvpx_vp9 {
                "libvpx-vp9"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libvpx-vp9 encoder".into(),
                ));
            }
        }
        (_, VideoCodec::Av1) => {
            if caps.has_libsvtav1 {
                "libsvtav1"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libsvtav1 encoder".into(),
                ));
            }
        }
    };
    Ok(chosen.to_string())
}

fn select_audio_encoder(tools: &MediaTools, config: &JobConfig) -> Result<String, EngineError> {
    let caps = &tools.capabilities;
    let chosen = match (config.output.format, config.output.audio_codec) {
        (OutputFormat::Webm, AudioCodec::Auto | AudioCodec::Opus) => {
            if caps.has_libopus {
                "libopus"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libopus encoder required for WebM".into(),
                ));
            }
        }
        (OutputFormat::Webm, _) => {
            return Err(EngineError::UnsupportedCombination(
                "WebM requires Opus (or Auto) audio codec".into(),
            ));
        }
        (_, AudioCodec::Auto | AudioCodec::Aac) => {
            if caps.has_aac {
                "aac"
            } else if caps.has_libmp3lame {
                "libmp3lame"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks AAC encoder".into(),
                ));
            }
        }
        (_, AudioCodec::Opus) => {
            if caps.has_libopus {
                "libopus"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libopus encoder".into(),
                ));
            }
        }
        (_, AudioCodec::Mp3) => {
            if caps.has_libmp3lame {
                "libmp3lame"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks libmp3lame encoder".into(),
                ));
            }
        }
        (_, AudioCodec::Flac) => {
            if caps.has_flac {
                "flac"
            } else {
                return Err(EngineError::UnsupportedCombination(
                    "FFmpeg lacks flac encoder".into(),
                ));
            }
        }
        (_, AudioCodec::Copy) => "aac",
    };
    Ok(chosen.to_string())
}

fn resolve_sample_rate(audio_codec: &str, requested: Option<u32>, dub_sr: u32) -> u32 {
    if audio_codec == "libopus" {
        return match requested.unwrap_or(48_000) {
            8_000 | 12_000 | 16_000 | 24_000 | 48_000 => requested.unwrap_or(48_000),
            _ => 48_000,
        };
    }
    if let Some(sr) = requested {
        return sr;
    }
    if matches!(dub_sr, 44_100 | 48_000 | 96_000) {
        dub_sr
    } else {
        48_000
    }
}

fn append_video_quality_args(args: &mut Vec<String>, codec: &str, config: &JobConfig) {
    let preset = config.output.quality_preset;
    match codec {
        "libx264" | "libx265" => {
            let speed_preset = match preset {
                QualityPreset::PreserveOriginal | QualityPreset::High => "medium",
                QualityPreset::Balanced => "medium",
                QualityPreset::Compact => "faster",
            };
            args.push("-preset".into());
            args.push(speed_preset.into());
            if let Some(kbps) = config.output.video_bitrate_kbps {
                args.push("-b:v".into());
                args.push(format!("{kbps}k"));
            } else {
                let crf = match (codec, preset) {
                    ("libx264", QualityPreset::PreserveOriginal) => "17",
                    ("libx264", QualityPreset::High) => "19",
                    ("libx264", QualityPreset::Balanced) => "22",
                    ("libx264", QualityPreset::Compact) => "26",
                    ("libx265", QualityPreset::PreserveOriginal) => "20",
                    ("libx265", QualityPreset::High) => "22",
                    ("libx265", QualityPreset::Balanced) => "25",
                    ("libx265", QualityPreset::Compact) => "29",
                    _ => "20",
                };
                args.push("-crf".into());
                args.push(crf.into());
            }
            args.push("-pix_fmt".into());
            args.push("yuv420p".into());
        }
        "libvpx-vp9" => {
            args.push("-deadline".into());
            args.push("good".into());
            args.push("-cpu-used".into());
            args.push("2".into());
            args.push("-row-mt".into());
            args.push("1".into());
            if let Some(kbps) = config.output.video_bitrate_kbps {
                args.push("-b:v".into());
                args.push(format!("{kbps}k"));
            } else {
                let crf = match preset {
                    QualityPreset::PreserveOriginal => "24",
                    QualityPreset::High => "28",
                    QualityPreset::Balanced => "32",
                    QualityPreset::Compact => "36",
                };
                args.push("-crf".into());
                args.push(crf.into());
                args.push("-b:v".into());
                args.push("0".into());
            }
            args.push("-pix_fmt".into());
            args.push("yuv420p".into());
        }
        "libsvtav1" => {
            args.push("-preset".into());
            args.push("6".into());
            if let Some(kbps) = config.output.video_bitrate_kbps {
                args.push("-b:v".into());
                args.push(format!("{kbps}k"));
            } else {
                let crf = match preset {
                    QualityPreset::PreserveOriginal => "24",
                    QualityPreset::High => "28",
                    QualityPreset::Balanced => "32",
                    QualityPreset::Compact => "36",
                };
                args.push("-crf".into());
                args.push(crf.into());
            }
        }
        _ => {}
    }
}

fn build_hardcoded_ass(
    config: &JobConfig,
    video_width: u32,
    video_height: u32,
) -> Result<String, EngineError> {
    match config.subtitle_source_mode {
        SubtitleSourceMode::None => Err(EngineError::InvalidConfig(
            "Subtitle source mode is None".into(),
        )),
        SubtitleSourceMode::OriginalOnly => {
            let path = config.original_subtitle_path.as_deref().ok_or_else(|| {
                EngineError::InvalidConfig("Original subtitle file path is missing".into())
            })?;
            if detect_format(path)? == SubtitleFileFormat::Ass {
                return Ok(std::fs::read_to_string(path)?);
            }
            let cues = parse_subtitle_file(path)?;
            Ok(generate_ass_script(
                &cues,
                None,
                video_width,
                video_height,
                &config.subtitle_style,
            ))
        }
        SubtitleSourceMode::TranslatedOnly => {
            let path = config.translated_subtitle_path.as_deref().ok_or_else(|| {
                EngineError::InvalidConfig("Translated subtitle file path is missing".into())
            })?;
            if detect_format(path)? == SubtitleFileFormat::Ass {
                return Ok(std::fs::read_to_string(path)?);
            }
            let cues = parse_subtitle_file(path)?;
            Ok(generate_ass_script(
                &cues,
                None,
                video_width,
                video_height,
                &config.subtitle_style,
            ))
        }
        SubtitleSourceMode::Bilingual => {
            if let Some(bi_path) = config.bilingual_subtitle_path.as_deref() {
                if detect_format(bi_path)? == SubtitleFileFormat::Ass {
                    return Ok(std::fs::read_to_string(bi_path)?);
                }
                let cues = parse_subtitle_file(bi_path)?;
                return Ok(generate_ass_script(
                    &cues,
                    None,
                    video_width,
                    video_height,
                    &config.subtitle_style,
                ));
            }
            let trans_path = config.translated_subtitle_path.as_deref().ok_or_else(|| {
                EngineError::InvalidConfig(
                    "Bilingual mode requires either a bilingual subtitle file or translated + original subtitle files".into(),
                )
            })?;
            let orig_path = config.original_subtitle_path.as_deref().ok_or_else(|| {
                EngineError::InvalidConfig(
                    "Bilingual mode requires original subtitle file when no single bilingual file is selected".into(),
                )
            })?;
            let trans_cues = parse_subtitle_file(trans_path)?;
            let orig_cues = parse_subtitle_file(orig_path)?;
            Ok(generate_ass_script(
                &trans_cues,
                Some(&orig_cues),
                video_width,
                video_height,
                &config.subtitle_style,
            ))
        }
    }
}

fn plan_soft_subtitles(
    config: &JobConfig,
    temp_artifacts: &mut Vec<TempArtifactSpec>,
    soft_subtitles: &mut Vec<PlannedSubtitleInput>,
) -> Result<(), EngineError> {
    match config.subtitle_source_mode {
        SubtitleSourceMode::None => {}
        SubtitleSourceMode::OriginalOnly => {
            let p = config.original_subtitle_path.clone().ok_or_else(|| {
                EngineError::InvalidConfig("Original subtitle file path is missing".into())
            })?;
            let is_ass = detect_format(&p)? == SubtitleFileFormat::Ass;
            soft_subtitles.push(PlannedSubtitleInput {
                path: Some(p),
                temp_artifact_index: None,
                language: config.original_sub_language_tag.clone(),
                title: "Original".to_string(),
                is_ass,
            });
        }
        SubtitleSourceMode::TranslatedOnly => {
            let p = config.translated_subtitle_path.clone().ok_or_else(|| {
                EngineError::InvalidConfig("Translated subtitle file path is missing".into())
            })?;
            let is_ass = detect_format(&p)? == SubtitleFileFormat::Ass;
            soft_subtitles.push(PlannedSubtitleInput {
                path: Some(p),
                temp_artifact_index: None,
                language: config.translated_sub_language_tag.clone(),
                title: "Translated".to_string(),
                is_ass,
            });
        }
        SubtitleSourceMode::Bilingual => {
            if let Some(bi_path) = config.bilingual_subtitle_path.clone() {
                let is_ass = detect_format(&bi_path)? == SubtitleFileFormat::Ass;
                soft_subtitles.push(PlannedSubtitleInput {
                    path: Some(bi_path),
                    temp_artifact_index: None,
                    language: config.translated_sub_language_tag.clone(),
                    title: "Bilingual".to_string(),
                    is_ass,
                });
            } else {
                let trans_path = config.translated_subtitle_path.as_deref().ok_or_else(|| {
                    EngineError::InvalidConfig(
                        "Translated subtitle file path is required for bilingual soft subtitles"
                            .into(),
                    )
                })?;
                let orig_path = config.original_subtitle_path.as_deref().ok_or_else(|| {
                    EngineError::InvalidConfig(
                        "Original subtitle file path is required for bilingual soft subtitles"
                            .into(),
                    )
                })?;
                let trans_cues = parse_subtitle_file(trans_path)?;
                let orig_cues = parse_subtitle_file(orig_path)?;
                let srt_text = generate_bilingual_srt(
                    &trans_cues,
                    &orig_cues,
                    config.subtitle_style.bilingual_order,
                );
                let idx = temp_artifacts.len();
                temp_artifacts.push(TempArtifactSpec::SoftSubtitleFile {
                    filename: "opendub_bilingual.srt".to_string(),
                    contents: srt_text,
                    language: config.translated_sub_language_tag.clone(),
                    title: "Bilingual".to_string(),
                    is_ass: false,
                });
                soft_subtitles.push(PlannedSubtitleInput {
                    path: None,
                    temp_artifact_index: Some(idx),
                    language: config.translated_sub_language_tag.clone(),
                    title: "Bilingual".to_string(),
                    is_ass: false,
                });
            }
        }
    }
    Ok(())
}
