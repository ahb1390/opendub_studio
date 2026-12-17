pub mod error;
pub mod planner;
pub mod probe;
pub mod runner;
pub mod subtitle;
pub mod timeline;
pub mod tools;
pub mod types;

pub use error::EngineError;
pub use planner::{
    ExecutionPlan, ExecutionPlanSummary, PlanAdvisory, ReencodeReason, VideoProcessingMode,
    build_execution_plan,
};
pub use probe::{
    AudioStreamInfo, MediaProbe, Rational, SubtitleStreamInfo, VideoStreamInfo, probe_media,
};
pub use runner::{CancelToken, available_disk_bytes, execute_plan};
pub use subtitle::{SubtitleFileFormat, SubtitleProbeInfo, probe_subtitle_file};
pub use timeline::{TimelineInputs, TimelinePlan, compute_timeline};
pub use tools::{FfmpegCapabilities, MediaTools, ToolOverrides, list_available_fonts};
pub use types::*;

/// High-level convenience facade for CLI and GUI callers.
pub struct OpenDubEngine {
    pub tools: MediaTools,
}

impl OpenDubEngine {
    pub fn discover(overrides: &ToolOverrides) -> Result<Self, EngineError> {
        let tools = MediaTools::discover(overrides)?;
        Ok(Self { tools })
    }

    pub fn inspect_media(&self, path: &std::path::Path) -> Result<MediaProbe, EngineError> {
        probe_media(&self.tools, path)
    }

    pub fn inspect_subtitle(
        &self,
        path: &std::path::Path,
    ) -> Result<SubtitleProbeInfo, EngineError> {
        probe_subtitle_file(path)
    }

    pub fn plan(&self, config: &JobConfig) -> Result<ExecutionPlan, EngineError> {
        build_execution_plan(&self.tools, config)
    }

    pub fn run<F>(
        &self,
        config: &JobConfig,
        cancel: &CancelToken,
        mut on_progress: F,
    ) -> Result<JobReport, EngineError>
    where
        F: FnMut(ProgressUpdate),
    {
        on_progress(ProgressUpdate {
            stage: ProcessingStage::InspectingInputs,
            percentage: 1.0,
            elapsed_ms: 0,
            eta_ms: None,
            speed_x: None,
            output_bytes: 0,
            fps: None,
            detail: None,
        });
        let plan = self.plan(config)?;
        execute_plan(&self.tools, config, &plan, cancel, on_progress)
    }
}
