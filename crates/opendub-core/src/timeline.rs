use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::types::{AudioMode, ShortDubTailPolicy};

/// Deterministic timeline synchronization plan computed from FFprobe stream data and Sync Offset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelinePlan {
    pub video_duration_ms: u64,
    pub video_start_ms: i64,
    pub dub_duration_ms: u64,
    pub dub_initial_start_ms: i64,
    pub user_sync_offset_ms: i64,
    /// Net shift applied to dubbed audio relative to t=0 (video start).
    pub effective_dub_shift_ms: i64,
    /// Positive delay applied before dubbed audio starts (`adelay`).
    pub dub_delay_ms: u64,
    /// Positive start trim applied to dubbed audio when `effective_dub_shift_ms < 0` (`atrim=start=...`).
    pub dub_trim_start_ms: u64,
    /// Timeline timestamp where dubbed audio ends.
    pub dub_end_ms: u64,

    pub orig_audio_present: bool,
    pub orig_audio_duration_ms: u64,
    /// Relative initial timestamp offset between original audio and video (`orig_start - video_start`).
    pub orig_relative_start_ms: i64,
    pub orig_delay_ms: u64,
    pub orig_trim_start_ms: u64,
    pub orig_end_ms: u64,

    /// Signed difference: `dub_end_ms - video_duration_ms`.
    /// Negative means dub ends earlier than video; positive means dub extends past video.
    pub dub_vs_video_delta_ms: i64,

    /// Definitive final output duration: max end time across video and all selected audio tracks.
    pub final_duration_ms: u64,
    /// Duration of pure black screen appended after the last video frame (`0` if dub <= video).
    pub black_tail_ms: u64,
    /// Silence padded after dub finishes (`final_duration_ms - dub_end_ms`).
    pub dub_silence_pad_ms: u64,
    /// Silence padded after original audio finishes (when used).
    pub orig_silence_pad_ms: u64,
}

#[derive(Debug, Clone)]
pub struct TimelineInputs {
    pub video_duration_ms: u64,
    pub video_start_ms: i64,
    pub dub_duration_ms: u64,
    pub dub_start_ms: i64,
    pub orig_audio: Option<(u64, i64)>,
    pub orig_audio_is_embedded: bool,
    pub audio_mode: AudioMode,
    pub short_dub_tail_policy: ShortDubTailPolicy,
    pub user_sync_offset_ms: i64,
}

/// Computes exact output duration, sync adjustments, black-screen duration, and silence padding
/// without any speed stretching (`1.0x` true audio speed always preserved).
pub fn compute_timeline(inputs: &TimelineInputs) -> Result<TimelinePlan, EngineError> {
    if inputs.video_duration_ms == 0 {
        return Err(EngineError::InvalidConfig(
            "Video duration is 0 ms".to_string(),
        ));
    }
    if inputs.dub_duration_ms == 0 {
        return Err(EngineError::InvalidConfig(
            "Dubbed audio duration is 0 ms".to_string(),
        ));
    }

    // Ignore sub-50ms container priming jitter (typical AAC/MP3 priming metadata ~21-26ms);
    // honor real non-zero stream start offsets (> 50ms).
    let dub_initial_start_ms = if inputs.dub_start_ms.abs() > 50 {
        inputs.dub_start_ms
    } else {
        0
    };

    let effective_dub_shift_ms = dub_initial_start_ms.saturating_add(inputs.user_sync_offset_ms);
    let (dub_delay_ms, dub_trim_start_ms, dub_end_ms) = if effective_dub_shift_ms >= 0 {
        let d = effective_dub_shift_ms as u64;
        (d, 0u64, d.saturating_add(inputs.dub_duration_ms))
    } else {
        let trim = (-effective_dub_shift_ms) as u64;
        if trim >= inputs.dub_duration_ms {
            return Err(EngineError::DubOffsetExceedsDuration {
                offset_ms: effective_dub_shift_ms,
                dub_duration_ms: inputs.dub_duration_ms,
            });
        }
        (0u64, trim, inputs.dub_duration_ms - trim)
    };

    let (
        orig_audio_present,
        orig_audio_duration_ms,
        orig_relative_start_ms,
        orig_delay_ms,
        orig_trim_start_ms,
        orig_end_ms,
    ) = if let Some((orig_dur, orig_start)) = inputs.orig_audio {
        let raw_rel = if inputs.orig_audio_is_embedded {
            orig_start.saturating_sub(inputs.video_start_ms)
        } else {
            orig_start
        };
        let rel = if raw_rel.abs() > 30 { raw_rel } else { 0 };
        let (delay, trim, end) = if rel >= 0 {
            let d = rel as u64;
            (d, 0u64, d.saturating_add(orig_dur))
        } else {
            let t = (-rel) as u64;
            (0u64, t, orig_dur.saturating_sub(t))
        };
        (true, orig_dur, rel, delay, trim, end)
    } else {
        (false, 0, 0, 0, 0, 0)
    };

    let orig_contributes_to_final_duration = match inputs.audio_mode {
        AudioMode::Mix | AudioMode::SeparateTracks => orig_audio_present,
        AudioMode::Replace => {
            orig_audio_present && inputs.short_dub_tail_policy == ShortDubTailPolicy::OriginalAudio
        }
    };

    let mut final_duration_ms = inputs.video_duration_ms.max(dub_end_ms);
    if orig_contributes_to_final_duration {
        final_duration_ms = final_duration_ms.max(orig_end_ms);
    }

    let black_tail_ms = final_duration_ms.saturating_sub(inputs.video_duration_ms);
    let dub_silence_pad_ms = final_duration_ms.saturating_sub(dub_end_ms);
    let orig_silence_pad_ms = if orig_audio_present {
        final_duration_ms.saturating_sub(orig_end_ms)
    } else {
        0
    };

    let dub_vs_video_delta_ms = (dub_end_ms as i128 - inputs.video_duration_ms as i128)
        .clamp(i64::MIN as i128, i64::MAX as i128) as i64;

    Ok(TimelinePlan {
        video_duration_ms: inputs.video_duration_ms,
        video_start_ms: inputs.video_start_ms,
        dub_duration_ms: inputs.dub_duration_ms,
        dub_initial_start_ms,
        user_sync_offset_ms: inputs.user_sync_offset_ms,
        effective_dub_shift_ms,
        dub_delay_ms,
        dub_trim_start_ms,
        dub_end_ms,
        orig_audio_present,
        orig_audio_duration_ms,
        orig_relative_start_ms,
        orig_delay_ms,
        orig_trim_start_ms,
        orig_end_ms,
        dub_vs_video_delta_ms,
        final_duration_ms,
        black_tail_ms,
        dub_silence_pad_ms,
        orig_silence_pad_ms,
    })
}

pub fn ms_to_ffmpeg_seconds(ms: u64) -> String {
    format!("{:.6}", (ms as f64) / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorter_dub_keeps_video_duration_and_pads_dub() {
        let plan = compute_timeline(&TimelineInputs {
            video_duration_ms: 420_000,
            video_start_ms: 0,
            dub_duration_ms: 390_000,
            dub_start_ms: 0,
            orig_audio: Some((420_000, 0)),
            orig_audio_is_embedded: true,
            audio_mode: AudioMode::Replace,
            short_dub_tail_policy: ShortDubTailPolicy::Silence,
            user_sync_offset_ms: 0,
        })
        .unwrap();

        assert_eq!(plan.final_duration_ms, 420_000);
        assert_eq!(plan.black_tail_ms, 0);
        assert_eq!(plan.dub_silence_pad_ms, 30_000);
        assert_eq!(plan.dub_vs_video_delta_ms, -30_000);
    }

    #[test]
    fn longer_dub_with_positive_offset_adds_exact_black_tail() {
        let plan = compute_timeline(&TimelineInputs {
            video_duration_ms: 660_000,
            video_start_ms: 0,
            dub_duration_ms: 665_000,
            dub_start_ms: 0,
            orig_audio: Some((660_000, 0)),
            orig_audio_is_embedded: true,
            audio_mode: AudioMode::Mix,
            short_dub_tail_policy: ShortDubTailPolicy::Silence,
            user_sync_offset_ms: 2_500,
        })
        .unwrap();

        assert_eq!(plan.dub_delay_ms, 2_500);
        assert_eq!(plan.dub_end_ms, 667_500);
        assert_eq!(plan.final_duration_ms, 667_500);
        assert_eq!(plan.black_tail_ms, 7_500);
        assert_eq!(plan.orig_silence_pad_ms, 7_500);
    }

    #[test]
    fn negative_offset_trims_start_without_speed_change() {
        let plan = compute_timeline(&TimelineInputs {
            video_duration_ms: 100_000,
            video_start_ms: 0,
            dub_duration_ms: 105_000,
            dub_start_ms: 0,
            orig_audio: None,
            orig_audio_is_embedded: false,
            audio_mode: AudioMode::Replace,
            short_dub_tail_policy: ShortDubTailPolicy::Silence,
            user_sync_offset_ms: -7_000,
        })
        .unwrap();

        assert_eq!(plan.dub_trim_start_ms, 7_000);
        assert_eq!(plan.dub_end_ms, 98_000);
        assert_eq!(plan.final_duration_ms, 100_000);
        assert_eq!(plan.black_tail_ms, 0);
        assert_eq!(plan.dub_silence_pad_ms, 2_000);
    }
}
