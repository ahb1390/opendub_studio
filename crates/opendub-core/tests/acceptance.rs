use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use opendub_core::{
    AudioMode, CancelToken, EngineError, JobConfig, OpenDubEngine, OriginalAudioSource,
    OutputFormat, ProcessingStage, QualityPreset, ShortDubTailPolicy, SubtitleEmbedMode,
    SubtitleSourceMode, ToolOverrides,
};
use tempfile::TempDir;

fn synth_video(path: &Path, duration_s: u32, width: u32, height: u32, fps: u32, freq_hz: u32) {
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc=duration={duration_s}:size={width}x{height}:rate={fps}"),
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency={freq_hz}:duration={duration_s}:sample_rate=48000"),
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-g",
            &(fps * 2).to_string(),
            "-c:a",
            "aac",
            "-b:a",
            "128k",
        ])
        .arg(path)
        .status()
        .expect("spawn ffmpeg for synth_video");
    assert!(
        status.success(),
        "synth_video failed for {}",
        path.display()
    );
}

fn synth_fast_long_video(path: &Path, duration_s: u32, width: u32, height: u32, fps: u32) {
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("color=c=navy:s={width}x{height}:r={fps}:d={duration_s}"),
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency=440:duration={duration_s}:sample_rate=48000"),
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-g",
            &(fps * 5).to_string(),
            "-c:a",
            "aac",
            "-b:a",
            "96k",
        ])
        .arg(path)
        .status()
        .expect("spawn ffmpeg for synth_fast_long_video");
    assert!(
        status.success(),
        "synth_fast_long_video failed for {}",
        path.display()
    );
}

fn synth_audio_wav(path: &Path, duration_s: u32, freq_hz: u32, sample_rate: u32) {
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency={freq_hz}:duration={duration_s}:sample_rate={sample_rate}"),
            "-c:a",
            "pcm_s16le",
        ])
        .arg(path)
        .status()
        .expect("spawn ffmpeg for synth_audio_wav");
    assert!(
        status.success(),
        "synth_audio_wav failed for {}",
        path.display()
    );
}

fn write_persian_srt(path: &Path) {
    let content = "\
1
00:00:00,500 --> 00:00:03,500
سلام! این یک آزمایش زیرنویس فارسی است.

2
00:00:04,000 --> 00:00:08,500
هماهنگ‌سازی خودکار صدا و تصویر در اوپن‌داب استودیو.

3
00:00:10,500 --> 00:00:13,500
ادامه زیرنویس روی صفحه سیاه انتهایی.
";
    fs::write(path, content).unwrap();
}

fn write_english_vtt(path: &Path) {
    let content = "\
WEBVTT

00:00:00.500 --> 00:00:03.500
Hello! This is an English subtitle track.

00:00:04.000 --> 00:00:08.500
Automatic audio-video sync in OpenDub Studio.

00:00:10.500 --> 00:00:13.500
Subtitle continuing during the black tail screen.
";
    fs::write(path, content).unwrap();
}

fn assert_duration_near(actual_ms: u64, expected_ms: u64, tolerance_ms: u64, label: &str) {
    let diff = actual_ms.abs_diff(expected_ms);
    assert!(
        diff <= tolerance_ms,
        "{label}: expected duration ~{expected_ms}ms, got {actual_ms}ms (diff={diff}ms > tol={tolerance_ms}ms)"
    );
}

fn max_luma_in_range(video: &Path, start_s: f64, end_s: f64) -> f64 {
    let out = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-ss",
            &format!("{start_s:.3}"),
            "-to",
            &format!("{end_s:.3}"),
            "-i",
        ])
        .arg(video)
        .args([
            "-vf",
            "signalstats,metadata=print:file=-",
            "-f",
            "null",
            "-",
        ])
        .output()
        .expect("run ffmpeg signalstats");
    let text = String::from_utf8_lossy(&out.stdout);
    let mut max_y = 0.0f64;
    let mut found = false;
    for line in text.lines() {
        if let Some(val) = line.trim().strip_prefix("lavfi.signalstats.YMAX=")
            && let Ok(v) = val.trim().parse::<f64>()
        {
            found = true;
            if v > max_y {
                max_y = v;
            }
        }
    }
    assert!(found, "No signalstats frames found in {start_s}..{end_s}");
    max_y
}

fn mean_volume_db_in_range(media: &Path, start_s: f64, end_s: f64) -> f64 {
    let out = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-ss",
            &format!("{start_s:.3}"),
            "-to",
            &format!("{end_s:.3}"),
            "-i",
        ])
        .arg(media)
        .args(["-af", "volumedetect", "-f", "null", "-"])
        .output()
        .expect("run ffmpeg volumedetect");
    let text = String::from_utf8_lossy(&out.stderr);
    for line in text.lines() {
        if let Some(idx) = line.find("mean_volume:") {
            let rest = &line[idx + "mean_volume:".len()..];
            let num_str = rest.split_whitespace().next().unwrap_or("-91.0");
            if let Ok(v) = num_str.parse::<f64>() {
                return v;
            }
        }
    }
    -91.0
}

#[test]
fn functional_sync_modes_subtitles_and_formats() {
    let engine = OpenDubEngine::discover(&ToolOverrides::default()).unwrap();
    let dir = TempDir::new().unwrap();
    let p = dir.path();

    let v10 = p.join("v10.mp4");
    synth_video(&v10, 10, 640, 360, 24, 440);

    let dub7 = p.join("dub7.wav");
    synth_audio_wav(&dub7, 7, 880, 44100);

    let dub14 = p.join("dub14.wav");
    synth_audio_wav(&dub14, 14, 660, 48000);

    let ext_orig = p.join("ext_orig.wav");
    synth_audio_wav(&ext_orig, 10, 330, 48000);

    let sub_fa = p.join("fa.srt");
    write_persian_srt(&sub_fa);
    let sub_en = p.join("en.vtt");
    write_english_vtt(&sub_en);

    // 1. Shorter dub -> Replace with Silence tail -> StreamCopy MP4
    let out_short = p.join("out_short.mp4");
    let cfg_short = JobConfig::new(v10.clone(), dub7.clone(), out_short.clone());
    let rep_short = engine.run(&cfg_short, &CancelToken::new(), |_| {}).unwrap();
    assert!(
        rep_short.video_stream_copied,
        "expected stream copy for shorter dub"
    );
    assert_eq!(rep_short.black_tail_ms, 0);
    assert_duration_near(
        rep_short.actual_duration_ms.unwrap(),
        10_000,
        250,
        "short_silence",
    );
    let probe_short = engine.inspect_media(&out_short).unwrap();
    assert_eq!(probe_short.video_streams.len(), 1);
    assert_eq!(probe_short.audio_streams.len(), 1);

    // 2. Shorter dub -> Replace with OriginalAudio tail -> verify tail is audible (> -40 dB)
    let out_orig_tail = p.join("out_orig_tail.mp4");
    let mut cfg_orig_tail = JobConfig::new(v10.clone(), dub7.clone(), out_orig_tail.clone());
    cfg_orig_tail.short_dub_tail_policy = ShortDubTailPolicy::OriginalAudio;
    let rep_tail = engine
        .run(&cfg_orig_tail, &CancelToken::new(), |_| {})
        .unwrap();
    assert!(rep_tail.video_stream_copied);
    assert_duration_near(
        rep_tail.actual_duration_ms.unwrap(),
        10_000,
        250,
        "short_orig_tail",
    );
    let tail_db = mean_volume_db_in_range(&out_orig_tail, 7.5, 9.5);
    assert!(
        tail_db > -30.0,
        "expected audible original tail, got {tail_db} dB"
    );

    // 3. Longer dub (14s vs 10s) -> automatic 4s pure black tail at exact resolution & FPS + Hardcoded Bilingual Persian RTL
    let out_black_sub = p.join("out_black_sub.mp4");
    let mut cfg_black = JobConfig::new(v10.clone(), dub14.clone(), out_black_sub.clone());
    cfg_black.subtitle_source_mode = SubtitleSourceMode::Bilingual;
    cfg_black.subtitle_embed_mode = SubtitleEmbedMode::Hardcoded;
    cfg_black.translated_subtitle_path = Some(sub_fa.clone());
    cfg_black.original_subtitle_path = Some(sub_en.clone());
    cfg_black.output.quality_preset = QualityPreset::High;
    let rep_black = engine.run(&cfg_black, &CancelToken::new(), |_| {}).unwrap();
    assert!(!rep_black.video_stream_copied);
    assert_eq!(rep_black.black_tail_ms, 4_000);
    assert_duration_near(
        rep_black.actual_duration_ms.unwrap(),
        14_000,
        250,
        "black_tail_sub",
    );
    let probe_black = engine.inspect_media(&out_black_sub).unwrap();
    let v_info = probe_black.primary_video().unwrap();
    assert_eq!((v_info.width, v_info.height), (640, 360));
    assert_eq!(v_info.effective_fps.num, 24);
    assert_eq!(v_info.effective_fps.den, 1);
    // Between 10.1s and 10.4s (before subtitle 3 starts at 10.5s), frame must be pure black!
    let ymax_black = max_luma_in_range(&out_black_sub, 10.1, 10.4);
    assert!(
        ymax_black <= 20.0,
        "expected pure black tail frame, got YMAX={ymax_black}"
    );
    // Between 11.0s and 12.0s (subtitle 3 is active), subtitle text must render over the black screen!
    let ymax_sub_on_black = max_luma_in_range(&out_black_sub, 11.0, 12.0);
    assert!(
        ymax_sub_on_black > 100.0,
        "expected hardcoded subtitle visible over black tail, got YMAX={ymax_sub_on_black}"
    );

    // 4. Positive Sync Offset (+4000ms on 7s dub -> ends at 11s -> 1s black tail)
    let out_pos = p.join("out_pos.mp4");
    let mut cfg_pos = JobConfig::new(v10.clone(), dub7.clone(), out_pos.clone());
    cfg_pos.sync_offset_ms = 4_000;
    let rep_pos = engine.run(&cfg_pos, &CancelToken::new(), |_| {}).unwrap();
    assert_eq!(rep_pos.black_tail_ms, 1_000);
    assert_duration_near(
        rep_pos.actual_duration_ms.unwrap(),
        11_000,
        250,
        "pos_offset",
    );

    // 5. Negative Sync Offset (-5000ms on 14s dub -> ends at 9s -> StreamCopy, 10s final)
    let out_neg = p.join("out_neg.mp4");
    let mut cfg_neg = JobConfig::new(v10.clone(), dub14.clone(), out_neg.clone());
    cfg_neg.sync_offset_ms = -5_000;
    let rep_neg = engine.run(&cfg_neg, &CancelToken::new(), |_| {}).unwrap();
    assert!(rep_neg.video_stream_copied);
    assert_eq!(rep_neg.black_tail_ms, 0);
    assert_duration_near(
        rep_neg.actual_duration_ms.unwrap(),
        10_000,
        250,
        "neg_offset",
    );

    // 6. Mix audio mode with external original audio + fade + anti-clipping + soft MP4 subtitle
    let out_mix = p.join("out_mix.mp4");
    let mut cfg_mix = JobConfig::new(v10.clone(), dub7.clone(), out_mix.clone());
    cfg_mix.audio_mode = AudioMode::Mix;
    cfg_mix.original_audio_source = OriginalAudioSource::External(ext_orig.clone());
    cfg_mix.mix_settings.original_volume = 0.35;
    cfg_mix.mix_settings.dub_volume = 1.0;
    cfg_mix.mix_settings.fade_ms = 100;
    cfg_mix.mix_settings.prevent_clipping = true;
    cfg_mix.subtitle_source_mode = SubtitleSourceMode::TranslatedOnly;
    cfg_mix.subtitle_embed_mode = SubtitleEmbedMode::Soft;
    cfg_mix.translated_subtitle_path = Some(sub_fa.clone());
    let rep_mix = engine.run(&cfg_mix, &CancelToken::new(), |_| {}).unwrap();
    assert!(rep_mix.video_stream_copied);
    let probe_mix = engine.inspect_media(&out_mix).unwrap();
    assert_eq!(probe_mix.audio_streams.len(), 1);
    assert_eq!(probe_mix.subtitle_streams.len(), 1);
    assert_eq!(probe_mix.subtitle_streams[0].codec_name, "mov_text");

    // 7. Separate tracks + Bilingual Soft Subtitles in MKV
    let out_mkv = p.join("out_sep.mkv");
    let mut cfg_mkv = JobConfig::new(v10.clone(), dub7.clone(), out_mkv.clone());
    cfg_mkv.output.format = OutputFormat::Mkv;
    cfg_mkv.audio_mode = AudioMode::SeparateTracks;
    cfg_mkv.subtitle_source_mode = SubtitleSourceMode::Bilingual;
    cfg_mkv.subtitle_embed_mode = SubtitleEmbedMode::Soft;
    cfg_mkv.translated_subtitle_path = Some(sub_fa.clone());
    cfg_mkv.original_subtitle_path = Some(sub_en.clone());
    let rep_mkv = engine.run(&cfg_mkv, &CancelToken::new(), |_| {}).unwrap();
    assert!(rep_mkv.video_stream_copied);
    let probe_mkv = engine.inspect_media(&out_mkv).unwrap();
    assert_eq!(probe_mkv.audio_streams.len(), 2);
    assert_eq!(probe_mkv.audio_streams[0].language.as_deref(), Some("fas"));
    assert_eq!(probe_mkv.audio_streams[1].language.as_deref(), Some("eng"));
    assert_eq!(probe_mkv.subtitle_streams.len(), 1);
    assert_eq!(probe_mkv.subtitle_streams[0].codec_name, "subrip");

    // 8. WebM output test (VP9 + Opus + WebVTT soft subtitle)
    let out_webm = p.join("out_web.webm");
    let mut cfg_webm = JobConfig::new(v10.clone(), dub7.clone(), out_webm.clone());
    cfg_webm.output.format = OutputFormat::Webm;
    cfg_webm.output.quality_preset = QualityPreset::Compact;
    cfg_webm.subtitle_source_mode = SubtitleSourceMode::OriginalOnly;
    cfg_webm.subtitle_embed_mode = SubtitleEmbedMode::Soft;
    cfg_webm.original_subtitle_path = Some(sub_en);
    let rep_webm = engine.run(&cfg_webm, &CancelToken::new(), |_| {}).unwrap();
    assert!(!rep_webm.video_stream_copied);
    let probe_webm = engine.inspect_media(&out_webm).unwrap();
    assert_eq!(probe_webm.primary_video().unwrap().codec_name, "vp9");
    assert_eq!(probe_webm.primary_audio().unwrap().codec_name, "opus");
    assert_eq!(probe_webm.subtitle_streams.len(), 1);
    assert_eq!(probe_webm.subtitle_streams[0].codec_name, "webvtt");
}

#[test]
fn cancellation_stops_ffmpeg_and_leaves_zero_temp_files() {
    let engine = OpenDubEngine::discover(&ToolOverrides::default()).unwrap();
    let dir = TempDir::new().unwrap();
    let p = dir.path();

    let v = p.join("v60.mp4");
    synth_fast_long_video(&v, 60, 1280, 720, 30);
    let dub = p.join("dub60.wav");
    synth_audio_wav(&dub, 60, 440, 48000);

    let out = p.join("cancelled_out.mp4");
    let mut cfg = JobConfig::new(v, dub, out.clone());
    // Force heavy re-encode so process stays running long enough to cancel mid-flight.
    cfg.output.quality_preset = QualityPreset::High;

    let cancel = CancelToken::new();
    let cancel_trigger = cancel.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(350));
        cancel_trigger.cancel();
    });

    let mut saw_cancelled_stage = false;
    let res = engine.run(&cfg, &cancel, |prog| {
        if prog.stage == ProcessingStage::Cancelled {
            saw_cancelled_stage = true;
        }
    });

    assert!(
        matches!(res, Err(EngineError::Cancelled)),
        "expected Cancelled, got {res:?}"
    );
    assert!(saw_cancelled_stage, "expected Cancelled progress stage");
    assert!(!out.exists(), "partial output file should not exist");

    // Ensure no `.opendub.*.tmp.*` files remain in destination directory.
    let leftover_tmps: Vec<_> = fs::read_dir(p)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".opendub."))
        .collect();
    assert!(
        leftover_tmps.is_empty(),
        "leftover temporary files remained after cancellation: {leftover_tmps:?}"
    );
}

#[test]
fn acceptance_long_durations_7_11_20_30_minutes() {
    let engine = OpenDubEngine::discover(&ToolOverrides::default()).unwrap();

    // 1. 7-minute video (420s): shorter dub (390s) + Mix + Soft Persian subtitle -> MP4
    {
        let dir = TempDir::new().unwrap();
        let p = dir.path();
        let v7 = p.join("v7m.mp4");
        synth_fast_long_video(&v7, 420, 640, 360, 24);
        let d7 = p.join("d7m.wav");
        synth_audio_wav(&d7, 390, 520, 48000);
        let sub7 = p.join("sub7.srt");
        write_persian_srt(&sub7);
        let out7 = p.join("out_7m.mp4");
        let mut cfg7 = JobConfig::new(v7, d7, out7.clone());
        cfg7.audio_mode = AudioMode::Mix;
        cfg7.subtitle_source_mode = SubtitleSourceMode::TranslatedOnly;
        cfg7.subtitle_embed_mode = SubtitleEmbedMode::Soft;
        cfg7.translated_subtitle_path = Some(sub7);
        let rep7 = engine.run(&cfg7, &CancelToken::new(), |_| {}).unwrap();
        assert_duration_near(
            rep7.actual_duration_ms.unwrap(),
            420_000,
            400,
            "7min_mix_mp4",
        );
        let pr7 = engine.inspect_media(&out7).unwrap();
        assert_eq!(pr7.video_streams.len(), 1);
        assert_eq!(pr7.audio_streams.len(), 1);
        assert_eq!(pr7.subtitle_streams.len(), 1);
    }

    // 2. 11-minute video (660s): longer dub (672s) -> automatic 12s black tail -> MKV
    {
        let dir = TempDir::new().unwrap();
        let p = dir.path();
        let v11 = p.join("v11m.mp4");
        synth_fast_long_video(&v11, 660, 640, 360, 24);
        let d11 = p.join("d11m.wav");
        synth_audio_wav(&d11, 672, 660, 48000);
        let out11 = p.join("out_11m.mkv");
        let mut cfg11 = JobConfig::new(v11, d11, out11.clone());
        cfg11.output.format = OutputFormat::Mkv;
        cfg11.output.quality_preset = QualityPreset::Compact;
        let rep11 = engine.run(&cfg11, &CancelToken::new(), |_| {}).unwrap();
        assert_eq!(rep11.black_tail_ms, 12_000);
        assert_duration_near(
            rep11.actual_duration_ms.unwrap(),
            672_000,
            400,
            "11min_longer_dub_mkv",
        );
        let ymax11 = max_luma_in_range(&out11, 662.0, 664.0);
        assert!(
            ymax11 <= 20.0,
            "11min black tail not pure black: YMAX={ymax11}"
        );
    }

    // 3. 20-minute video (1200s): SeparateTracks + Positive Offset (+3000ms on 1195s dub -> 1198s <= 1200s) -> MKV
    {
        let dir = TempDir::new().unwrap();
        let p = dir.path();
        let v20 = p.join("v20m.mp4");
        synth_fast_long_video(&v20, 1200, 640, 360, 24);
        let d20 = p.join("d20m.wav");
        synth_audio_wav(&d20, 1195, 500, 48000);
        let out20 = p.join("out_20m.mkv");
        let mut cfg20 = JobConfig::new(v20, d20, out20.clone());
        cfg20.output.format = OutputFormat::Mkv;
        cfg20.audio_mode = AudioMode::SeparateTracks;
        cfg20.sync_offset_ms = 3_000;
        let rep20 = engine.run(&cfg20, &CancelToken::new(), |_| {}).unwrap();
        assert!(rep20.video_stream_copied);
        assert_duration_near(
            rep20.actual_duration_ms.unwrap(),
            1_200_000,
            400,
            "20min_separate_mkv",
        );
        let pr20 = engine.inspect_media(&out20).unwrap();
        assert_eq!(pr20.audio_streams.len(), 2);
    }

    // 4. 30-minute video (1800s): Negative Offset (-2000ms on 1790s dub -> 1788s) + Soft Sub -> MP4
    {
        let dir = TempDir::new().unwrap();
        let p = dir.path();
        let v30 = p.join("v30m.mp4");
        synth_fast_long_video(&v30, 1800, 640, 360, 24);
        let d30 = p.join("d30m.wav");
        synth_audio_wav(&d30, 1790, 440, 48000);
        let sub30 = p.join("sub30.srt");
        write_persian_srt(&sub30);
        let out30 = p.join("out_30m.mp4");
        let mut cfg30 = JobConfig::new(v30, d30, out30.clone());
        cfg30.sync_offset_ms = -2_000;
        cfg30.subtitle_source_mode = SubtitleSourceMode::TranslatedOnly;
        cfg30.subtitle_embed_mode = SubtitleEmbedMode::Soft;
        cfg30.translated_subtitle_path = Some(sub30);
        let rep30 = engine.run(&cfg30, &CancelToken::new(), |_| {}).unwrap();
        assert!(rep30.video_stream_copied);
        assert_duration_near(
            rep30.actual_duration_ms.unwrap(),
            1_800_000,
            400,
            "30min_mp4",
        );
        let pr30 = engine.inspect_media(&out30).unwrap();
        assert_eq!(pr30.video_streams.len(), 1);
        assert_eq!(pr30.audio_streams.len(), 1);
        assert_eq!(pr30.subtitle_streams.len(), 1);
    }
}
