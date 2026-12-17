use std::collections::VecDeque;
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use crate::error::EngineError;
use crate::planner::{ExecutionPlan, TempArtifactSpec, VideoProcessingMode};
use crate::probe::probe_media;
use crate::tools::MediaTools;
use crate::types::{JobConfig, JobReport, ProcessingStage, ProgressUpdate};

/// Thread-safe handle allowing instant cancellation of an in-flight FFmpeg job.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
    pgid: Arc<AtomicI32>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        let pgid = self.pgid.load(Ordering::SeqCst);
        if pgid > 0 {
            unsafe {
                libc::kill(-pgid, libc::SIGTERM);
            }
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    fn set_pgid(&self, pid: i32) {
        self.pgid.store(pid, Ordering::SeqCst);
    }

    fn clear_pgid(&self) {
        self.pgid.store(0, Ordering::SeqCst);
    }
}

/// Returns available free bytes on the filesystem containing `path` (or its nearest existing ancestor).
pub fn available_disk_bytes(path: &Path) -> Result<u64, EngineError> {
    let mut probe_path = path.to_path_buf();
    while !probe_path.exists() {
        if !probe_path.pop() {
            probe_path = PathBuf::from("/");
            break;
        }
    }
    let c_path = CString::new(probe_path.as_os_str().as_bytes())
        .map_err(|_| EngineError::InvalidConfig("Invalid path encoding".into()))?;
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stat) != 0 {
            return Err(EngineError::Io(std::io::Error::last_os_error()));
        }
        Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
    }
}

/// Guard ensuring temporary output file is always removed unless explicitly committed.
struct TempOutputGuard {
    path: PathBuf,
    committed: bool,
}

impl TempOutputGuard {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            committed: false,
        }
    }

    fn commit(mut self, final_path: &Path) -> Result<(), EngineError> {
        fs::rename(&self.path, final_path)?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for TempOutputGuard {
    fn drop(&mut self) {
        if !self.committed && self.path.exists() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Executes a planned FFmpeg job in a streaming subprocess with disk checks, progress callbacks,
/// atomic output writing, and safe cancellation cleanup.
pub fn execute_plan<F>(
    tools: &MediaTools,
    config: &JobConfig,
    plan: &ExecutionPlan,
    cancel_token: &CancelToken,
    mut on_progress: F,
) -> Result<JobReport, EngineError>
where
    F: FnMut(ProgressUpdate),
{
    let start_instant = Instant::now();

    let emit = |cb: &mut F,
                stage: ProcessingStage,
                pct: f64,
                eta_ms: Option<u64>,
                speed_x: Option<f64>,
                output_bytes: u64,
                fps: Option<f64>,
                detail: Option<String>| {
        cb(ProgressUpdate {
            stage,
            percentage: pct.clamp(0.0, 100.0),
            elapsed_ms: start_instant.elapsed().as_millis() as u64,
            eta_ms,
            speed_x,
            output_bytes,
            fps,
            detail,
        });
    };

    if cancel_token.is_cancelled() {
        emit(
            &mut on_progress,
            ProcessingStage::Cancelled,
            0.0,
            None,
            None,
            0,
            None,
            None,
        );
        return Err(EngineError::Cancelled);
    }

    emit(
        &mut on_progress,
        ProcessingStage::Preparing,
        2.0,
        None,
        None,
        0,
        None,
        None,
    );

    // Ensure destination parent exists and has sufficient disk space.
    let output_parent = config
        .output_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !output_parent.exists() {
        fs::create_dir_all(output_parent)?;
    }

    let avail_out = available_disk_bytes(output_parent)?;
    let required = plan.summary.estimated_required_disk_bytes;
    if avail_out < required {
        emit(
            &mut on_progress,
            ProcessingStage::Failed,
            0.0,
            None,
            None,
            0,
            None,
            None,
        );
        return Err(EngineError::InsufficientDiskSpace {
            path: output_parent.to_path_buf(),
            required_bytes: required,
            available_bytes: avail_out,
        });
    }

    // Materialize temporary subtitle artifacts inside an auto-cleaning temp directory.
    let temp_dir = TempDir::new()?;
    let mut temp_artifact_paths = Vec::with_capacity(plan.temp_artifacts.len());
    for artifact in &plan.temp_artifacts {
        let (filename, contents) = match artifact {
            TempArtifactSpec::AssFile { filename, contents } => (filename, contents),
            TempArtifactSpec::SoftSubtitleFile {
                filename, contents, ..
            } => (filename, contents),
        };
        let p = temp_dir.path().join(filename);
        let mut f = File::create(&p)?;
        f.write_all(contents.as_bytes())?;
        temp_artifact_paths.push(p);
    }

    // Create temp output file in same directory as destination for atomic rename.
    let file_stem = config
        .output_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let pid = std::process::id();
    let temp_output_path = output_parent.join(format!(
        ".{file_stem}.opendub.{pid}.tmp.{}",
        config.output.format.extension()
    ));
    let guard = TempOutputGuard::new(temp_output_path.clone());

    let args = plan.build_ffmpeg_args(config, &temp_artifact_paths, &temp_output_path)?;

    let active_stage = match &plan.summary.video_mode {
        VideoProcessingMode::StreamCopy { .. } => ProcessingStage::MuxingAudioVideo,
        VideoProcessingMode::Reencode { .. } => ProcessingStage::Encoding,
    };
    emit(
        &mut on_progress,
        active_stage,
        3.0,
        None,
        None,
        0,
        None,
        None,
    );

    let mut cmd = Command::new(&tools.ffmpeg);
    cmd.args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    unsafe {
        cmd.pre_exec(|| {
            // Own process group so cancellation reliably terminates FFmpeg and any child threads.
            libc::setpgid(0, 0);
            Ok(())
        });
    }

    let mut child: Child = cmd.spawn()?;
    let child_pid = child.id() as i32;
    cancel_token.set_pgid(child_pid);

    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    // Bounded stderr ring buffer to preserve useful diagnostics without unbounded RAM growth.
    let stderr_handle = thread::spawn(move || -> Vec<String> {
        let reader = BufReader::new(stderr);
        let mut ring: VecDeque<String> = VecDeque::with_capacity(80);
        for line in reader.lines().map_while(Result::ok) {
            if ring.len() >= 80 {
                ring.pop_front();
            }
            ring.push_back(line);
        }
        ring.into_iter().collect()
    });

    // Cancellation watchdog: sends 'q' -> SIGTERM -> SIGKILL if user cancels.
    let cancel_watch = cancel_token.clone();
    let child_stdin = child.stdin.take();
    let finished_flag = Arc::new(AtomicBool::new(false));
    let finished_watch = finished_flag.clone();
    let watch_handle = thread::spawn(move || {
        let mut child_stdin = child_stdin;
        while !finished_watch.load(Ordering::SeqCst) {
            if cancel_watch.is_cancelled() {
                if let Some(ref mut sin) = child_stdin {
                    let _ = sin.write_all(b"q\n");
                    let _ = sin.flush();
                }
                unsafe {
                    libc::kill(-child_pid, libc::SIGTERM);
                }
                thread::sleep(Duration::from_millis(1200));
                if !finished_watch.load(Ordering::SeqCst) {
                    unsafe {
                        libc::kill(-child_pid, libc::SIGKILL);
                    }
                }
                break;
            }
            thread::sleep(Duration::from_millis(80));
        }
    });

    // Stream-parse `-progress pipe:1`.
    let total_us = (plan.summary.timeline.final_duration_ms.max(1)) as f64 * 1000.0;
    let mut cur_out_us: u64 = 0;
    let mut cur_speed: Option<f64> = None;
    let mut cur_bytes: u64 = 0;
    let mut cur_fps: Option<f64> = None;
    let mut smoothed_speed: Option<f64> = None;

    let stdout_reader = BufReader::new(stdout);
    for line in stdout_reader.lines().map_while(Result::ok) {
        if cancel_token.is_cancelled() {
            break;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "out_time_us" | "out_time_ms" => {
                if let Ok(v) = val.parse::<u64>() {
                    cur_out_us = v;
                }
            }
            "total_size" => {
                if let Ok(v) = val.parse::<u64>() {
                    cur_bytes = v;
                }
            }
            "fps" => {
                if let Ok(v) = val.parse::<f64>()
                    && v > 0.0
                {
                    cur_fps = Some(v);
                }
            }
            "speed" => {
                let s = val.trim_end_matches('x').trim();
                if let Ok(v) = s.parse::<f64>()
                    && v > 0.0
                    && v.is_finite()
                {
                    cur_speed = Some(v);
                    smoothed_speed = Some(match smoothed_speed {
                        Some(prev) => prev * 0.7 + v * 0.3,
                        None => v,
                    });
                }
            }
            "progress" => {
                let ratio = (cur_out_us as f64 / total_us).clamp(0.0, 1.0);
                let pct = 3.0 + ratio * 94.0;
                let eta_ms = if let Some(spd) = smoothed_speed {
                    if spd > 0.01 && cur_out_us < total_us as u64 {
                        let rem_media_ms = (total_us - cur_out_us as f64) / 1000.0;
                        Some((rem_media_ms / spd).round() as u64)
                    } else {
                        Some(0)
                    }
                } else {
                    None
                };

                let stage = if val == "end" {
                    ProcessingStage::WritingOutput
                } else {
                    active_stage
                };
                emit(
                    &mut on_progress,
                    stage,
                    pct,
                    eta_ms,
                    cur_speed,
                    cur_bytes,
                    cur_fps,
                    None,
                );
            }
            _ => {}
        }
    }

    let status = child.wait()?;
    finished_flag.store(true, Ordering::SeqCst);
    cancel_token.clear_pgid();
    let _ = watch_handle.join();
    let stderr_lines = stderr_handle.join().unwrap_or_default();

    if cancel_token.is_cancelled() {
        emit(
            &mut on_progress,
            ProcessingStage::Cancelled,
            0.0,
            None,
            None,
            0,
            None,
            None,
        );
        return Err(EngineError::Cancelled);
    }

    if !status.success() {
        let tail = stderr_lines
            .into_iter()
            .rev()
            .take(8)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        emit(
            &mut on_progress,
            ProcessingStage::Failed,
            0.0,
            None,
            None,
            0,
            None,
            Some(tail.clone()),
        );
        return Err(EngineError::FfmpegFailed {
            exit_code: status.code(),
            detail: tail,
        });
    }

    emit(
        &mut on_progress,
        ProcessingStage::WritingOutput,
        98.0,
        Some(0),
        cur_speed,
        cur_bytes,
        cur_fps,
        None,
    );

    let meta = fs::metadata(&temp_output_path).map_err(|e| {
        EngineError::OutputVerificationFailed(format!("Temporary output missing: {e}"))
    })?;
    if meta.len() == 0 {
        return Err(EngineError::OutputVerificationFailed(
            "Output file is empty (0 bytes)".to_string(),
        ));
    }

    let actual_duration_ms = if config.verify_output {
        let out_probe = probe_media(tools, &temp_output_path)?;
        if out_probe.video_streams.is_empty() || out_probe.audio_streams.is_empty() {
            return Err(EngineError::OutputVerificationFailed(
                "Output is missing expected video or audio stream".to_string(),
            ));
        }
        Some(out_probe.format_duration_ms)
    } else {
        None
    };

    guard.commit(&config.output_path)?;
    let final_bytes = fs::metadata(&config.output_path)
        .map(|m| m.len())
        .unwrap_or(meta.len());

    emit(
        &mut on_progress,
        ProcessingStage::Completed,
        100.0,
        Some(0),
        cur_speed,
        final_bytes,
        cur_fps,
        None,
    );

    Ok(JobReport {
        output_path: config.output_path.clone(),
        output_bytes: final_bytes,
        elapsed_ms: start_instant.elapsed().as_millis() as u64,
        expected_duration_ms: plan.summary.timeline.final_duration_ms,
        actual_duration_ms,
        black_tail_ms: plan.summary.timeline.black_tail_ms,
        video_stream_copied: matches!(
            plan.summary.video_mode,
            VideoProcessingMode::StreamCopy { .. }
        ),
        warnings: plan
            .summary
            .advisories
            .iter()
            .map(|a| a.message_en.clone())
            .collect(),
    })
}
