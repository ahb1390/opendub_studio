use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::types::{BilingualOrder, SubtitleBackground, SubtitlePosition, SubtitleStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleFileFormat {
    Srt,
    Vtt,
    Ass,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleCue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleProbeInfo {
    pub format: SubtitleFileFormat,
    pub cue_count: usize,
    pub first_cue_ms: Option<u64>,
    pub last_cue_ms: Option<u64>,
    pub has_rtl: bool,
}

/// Parses and validates an `.srt`, `.vtt`, or `.ass` file.
pub fn probe_subtitle_file(path: &Path) -> Result<SubtitleProbeInfo, EngineError> {
    if !path.is_file() {
        return Err(EngineError::InputNotFound(path.to_path_buf()));
    }
    let format = detect_format(path)?;
    if format == SubtitleFileFormat::Ass {
        let raw = fs::read_to_string(path).map_err(|e| EngineError::SubtitleParseError {
            path: path.to_path_buf(),
            detail: e.to_string(),
        })?;
        let has_rtl = contains_rtl(&raw);
        let cue_count = raw
            .lines()
            .filter(|l| l.trim_start().starts_with("Dialogue:"))
            .count();
        return Ok(SubtitleProbeInfo {
            format,
            cue_count,
            first_cue_ms: None,
            last_cue_ms: None,
            has_rtl,
        });
    }

    let cues = parse_subtitle_file(path)?;
    let has_rtl = cues.iter().any(|c| contains_rtl(&c.text));
    Ok(SubtitleProbeInfo {
        format,
        cue_count: cues.len(),
        first_cue_ms: cues.first().map(|c| c.start_ms),
        last_cue_ms: cues.last().map(|c| c.end_ms),
        has_rtl,
    })
}

pub fn detect_format(path: &Path) -> Result<SubtitleFileFormat, EngineError> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "srt" => Ok(SubtitleFileFormat::Srt),
        "vtt" => Ok(SubtitleFileFormat::Vtt),
        "ass" | "ssa" => Ok(SubtitleFileFormat::Ass),
        _ => {
            let content = fs::read_to_string(path).unwrap_or_default();
            if content.trim_start_matches('\u{FEFF}').starts_with("WEBVTT") {
                Ok(SubtitleFileFormat::Vtt)
            } else if content.contains("[Script Info]") {
                Ok(SubtitleFileFormat::Ass)
            } else {
                Ok(SubtitleFileFormat::Srt)
            }
        }
    }
}

/// Parses `.srt` or `.vtt` into normalized cues.
pub fn parse_subtitle_file(path: &Path) -> Result<Vec<SubtitleCue>, EngineError> {
    if !path.is_file() {
        return Err(EngineError::InputNotFound(path.to_path_buf()));
    }
    let raw = fs::read_to_string(path).map_err(|e| EngineError::SubtitleParseError {
        path: path.to_path_buf(),
        detail: e.to_string(),
    })?;

    let format = detect_format(path)?;
    match format {
        SubtitleFileFormat::Srt => parse_srt(&raw, path),
        SubtitleFileFormat::Vtt => parse_vtt(&raw, path),
        SubtitleFileFormat::Ass => parse_ass_dialogues(&raw),
    }
}

fn parse_srt(raw: &str, path: &Path) -> Result<Vec<SubtitleCue>, EngineError> {
    let normalized = raw
        .trim_start_matches('\u{FEFF}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut cues = Vec::new();

    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(|l| l.trim_end())
            .filter(|l| !l.trim().is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let timing_idx = if lines[0].contains("-->") {
            0
        } else if lines.len() >= 2 && lines[1].contains("-->") {
            1
        } else {
            continue;
        };

        let (start_ms, end_ms) = parse_timing_line(lines[timing_idx]).ok_or_else(|| {
            EngineError::SubtitleParseError {
                path: path.to_path_buf(),
                detail: format!("Invalid SRT timing line: '{}'", lines[timing_idx]),
            }
        })?;

        let text = lines[timing_idx + 1..]
            .iter()
            .map(|l| strip_inline_markup(l))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();

        if !text.is_empty() {
            cues.push(SubtitleCue {
                start_ms,
                end_ms: end_ms.max(start_ms + 50),
                text,
            });
        }
    }

    if cues.is_empty() {
        return Err(EngineError::SubtitleParseError {
            path: path.to_path_buf(),
            detail: "No valid subtitle cues found".to_string(),
        });
    }
    Ok(cues)
}

fn parse_vtt(raw: &str, path: &Path) -> Result<Vec<SubtitleCue>, EngineError> {
    let normalized = raw
        .trim_start_matches('\u{FEFF}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut cues = Vec::new();

    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(|l| l.trim_end())
            .filter(|l| !l.trim().is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let first = lines[0].trim();
        if first.starts_with("WEBVTT")
            || first.starts_with("NOTE")
            || first.starts_with("STYLE")
            || first.starts_with("REGION")
        {
            continue;
        }

        let timing_idx = if lines[0].contains("-->") {
            0
        } else if lines.len() >= 2 && lines[1].contains("-->") {
            1
        } else {
            continue;
        };

        let (start_ms, end_ms) = parse_timing_line(lines[timing_idx]).ok_or_else(|| {
            EngineError::SubtitleParseError {
                path: path.to_path_buf(),
                detail: format!("Invalid VTT timing line: '{}'", lines[timing_idx]),
            }
        })?;

        let text = lines[timing_idx + 1..]
            .iter()
            .map(|l| strip_inline_markup(l))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();

        if !text.is_empty() {
            cues.push(SubtitleCue {
                start_ms,
                end_ms: end_ms.max(start_ms + 50),
                text,
            });
        }
    }

    if cues.is_empty() {
        return Err(EngineError::SubtitleParseError {
            path: path.to_path_buf(),
            detail: "No valid WebVTT cues found".to_string(),
        });
    }
    Ok(cues)
}

fn parse_ass_dialogues(raw: &str) -> Result<Vec<SubtitleCue>, EngineError> {
    let mut cues = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Dialogue:") {
            let parts: Vec<&str> = rest.splitn(10, ',').collect();
            if parts.len() == 10
                && let (Some(start_ms), Some(end_ms)) =
                    (parse_timestamp_ms(parts[1]), parse_timestamp_ms(parts[2]))
            {
                let text = parts[9].replace("\\N", "\n").replace("\\n", "\n");
                cues.push(SubtitleCue {
                    start_ms,
                    end_ms: end_ms.max(start_ms + 50),
                    text,
                });
            }
        }
    }
    Ok(cues)
}

fn parse_timing_line(line: &str) -> Option<(u64, u64)> {
    let (left, right) = line.split_once("-->")?;
    let start_ms = parse_timestamp_ms(left.trim())?;
    let end_token = right.split_whitespace().next()?;
    let end_ms = parse_timestamp_ms(end_token)?;
    Some((start_ms, end_ms))
}

fn parse_timestamp_ms(token: &str) -> Option<u64> {
    let clean = token.trim().replace(',', ".");
    let parts: Vec<&str> = clean.split(':').collect();
    let (h, m, s_part) = match parts.len() {
        2 => (0u64, parts[0].parse::<u64>().ok()?, parts[1]),
        3 => (
            parts[0].parse::<u64>().ok()?,
            parts[1].parse::<u64>().ok()?,
            parts[2],
        ),
        _ => return None,
    };

    let (sec_str, frac_str) = match s_part.split_once('.') {
        Some((s, f)) => (s, f),
        None => (s_part, "0"),
    };
    let s = sec_str.parse::<u64>().ok()?;
    let mut padded = frac_str.chars().take(3).collect::<String>();
    while padded.len() < 3 {
        padded.push('0');
    }
    let ms = padded.parse::<u64>().ok()?;
    Some(((h * 3600 + m * 60 + s) * 1000) + ms)
}

fn strip_inline_markup(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tag = false;
    for ch in line.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// Returns true if string contains Arabic/Persian script characters.
pub fn contains_rtl(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x0600..=0x06FF
                | 0x0750..=0x077F
                | 0x08A0..=0x08FF
                | 0xFB50..=0xFDFF
                | 0xFE70..=0xFEFF
        )
    })
}

/// Generates a stylized ASS subtitle script supporting single-language or bilingual RTL/Persian tracks.
pub fn generate_ass_script(
    primary_cues: &[SubtitleCue],
    secondary_cues: Option<&[SubtitleCue]>,
    video_width: u32,
    video_height: u32,
    style: &SubtitleStyle,
) -> String {
    let play_res_x = video_width.max(320);
    let play_res_y = video_height.max(240);

    // Scale font size proportionally against a 720p baseline if video is much larger/smaller.
    let scale = (play_res_y as f32 / 720.0).clamp(0.65, 2.2);
    let primary_font_size = ((style.font_size as f32) * scale).round().max(14.0) as u32;
    let secondary_font_size = ((primary_font_size as f32) * 0.88).round().max(12.0) as u32;
    let margin_v_base = ((style.margin_v as f32) * scale).round().max(10.0) as u32;
    let margin_v_top_slot = margin_v_base + primary_font_size + (primary_font_size / 2).max(10);

    let alignment = match style.position {
        SubtitlePosition::Bottom => 2,
        SubtitlePosition::Middle => 5,
        SubtitlePosition::Top => 8,
    };

    let (border_style, outline_width, back_alpha) = match style.background {
        SubtitleBackground::OutlineOnly => (1, 2.2, 0x00u8),
        SubtitleBackground::OpaqueBox => (3, 4.0, 0x00u8),
        SubtitleBackground::TranslucentBox => (3, 4.0, 0x68u8),
    };

    let primary_color_ass = hex_to_ass_color(&style.primary_color, 0x00);
    let secondary_color_ass = hex_to_ass_color(&style.secondary_color, 0x00);
    let back_color_ass = hex_to_ass_color(&style.back_color, back_alpha);
    let outline_color_ass = match style.background {
        SubtitleBackground::OutlineOnly => hex_to_ass_color(&style.back_color, 0x00),
        _ => back_color_ass.clone(),
    };

    let bold_flag = if style.bold { -1 } else { 0 };
    let has_bilingual = secondary_cues.is_some();

    let (primary_margin_v, secondary_margin_v) = if !has_bilingual {
        (margin_v_base, margin_v_base)
    } else {
        match (style.position, style.bilingual_order) {
            (SubtitlePosition::Top, BilingualOrder::TranslatedTopOriginalBottom) => {
                (margin_v_base, margin_v_top_slot)
            }
            (SubtitlePosition::Top, BilingualOrder::OriginalTopTranslatedBottom) => {
                (margin_v_top_slot, margin_v_base)
            }
            (_, BilingualOrder::TranslatedTopOriginalBottom) => (margin_v_top_slot, margin_v_base),
            (_, BilingualOrder::OriginalTopTranslatedBottom) => (margin_v_base, margin_v_top_slot),
        }
    };

    let mut out = String::new();
    out.push_str("[Script Info]\n");
    out.push_str("Title: OpenDub Video Studio Subtitles\n");
    out.push_str("ScriptType: v4.00+\n");
    out.push_str("WrapStyle: 0\n");
    out.push_str("Collisions: Normal\n");
    out.push_str(&format!("PlayResX: {play_res_x}\n"));
    out.push_str(&format!("PlayResY: {play_res_y}\n"));
    out.push_str("ScaledBorderAndShadow: yes\n\n");

    out.push_str("[V4+ Styles]\n");
    out.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    out.push_str(&format!(
        "Style: Primary,{},{},{primary_color_ass},{primary_color_ass},{outline_color_ass},{back_color_ass},{bold_flag},0,0,0,100,100,0,0,{border_style},{outline_width:.1},0,{alignment},24,24,{primary_margin_v},1\n",
        style.font_name, primary_font_size
    ));
    if has_bilingual {
        out.push_str(&format!(
            "Style: Secondary,{},{},{secondary_color_ass},{secondary_color_ass},{outline_color_ass},{back_color_ass},0,0,0,0,100,100,0,0,{border_style},{outline_width:.1},0,{alignment},24,24,{secondary_margin_v},1\n",
            style.font_name, secondary_font_size
        ));
    }

    out.push_str("\n[Events]\n");
    out.push_str(
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
    );

    for cue in primary_cues {
        let start = format_ass_time(cue.start_ms);
        let end = format_ass_time(cue.end_ms);
        let formatted = format_ass_text(&cue.text, style.force_rtl);
        out.push_str(&format!(
            "Dialogue: 0,{start},{end},Primary,,0,0,0,,{formatted}\n"
        ));
    }

    if let Some(sec) = secondary_cues {
        for cue in sec {
            let start = format_ass_time(cue.start_ms);
            let end = format_ass_time(cue.end_ms);
            let formatted = format_ass_text(&cue.text, style.force_rtl);
            out.push_str(&format!(
                "Dialogue: 0,{start},{end},Secondary,,0,0,0,,{formatted}\n"
            ));
        }
    }

    out
}

/// Writes a merged bilingual SRT file (combining original and translated cues) for soft subtitle muxing.
pub fn generate_bilingual_srt(
    translated: &[SubtitleCue],
    original: &[SubtitleCue],
    order: BilingualOrder,
) -> String {
    let mut events: Vec<(u64, u64, String)> = Vec::new();

    // Collect all time boundaries to create clean non-overlapping bilingual intervals when cues overlap.
    let mut points = Vec::with_capacity((translated.len() + original.len()) * 2);
    for c in translated.iter().chain(original.iter()) {
        points.push(c.start_ms);
        points.push(c.end_ms);
    }
    points.sort_unstable();
    points.dedup();

    for win in points.windows(2) {
        let a = win[0];
        let b = win[1];
        if b <= a {
            continue;
        }
        let mid = a + (b - a) / 2;
        let t_lines: Vec<&str> = translated
            .iter()
            .filter(|c| c.start_ms <= mid && mid < c.end_ms)
            .map(|c| c.text.as_str())
            .collect();
        let o_lines: Vec<&str> = original
            .iter()
            .filter(|c| c.start_ms <= mid && mid < c.end_ms)
            .map(|c| c.text.as_str())
            .collect();

        if t_lines.is_empty() && o_lines.is_empty() {
            continue;
        }

        let t_joined = t_lines.join("\n");
        let o_joined = o_lines.join("\n");
        let combined = match (t_joined.is_empty(), o_joined.is_empty(), order) {
            (false, true, _) => t_joined,
            (true, false, _) => o_joined,
            (false, false, BilingualOrder::TranslatedTopOriginalBottom) => {
                format!("{t_joined}\n{o_joined}")
            }
            (false, false, BilingualOrder::OriginalTopTranslatedBottom) => {
                format!("{o_joined}\n{t_joined}")
            }
            (true, true, _) => continue,
        };

        if let Some(last) = events.last_mut()
            && last.1 == a
            && last.2 == combined
        {
            last.1 = b;
            continue;
        }
        events.push((a, b, combined));
    }

    let mut out = String::new();
    for (idx, (start, end, text)) in events.into_iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_srt_time(start),
            format_srt_time(end),
            text
        ));
    }
    out
}

fn format_ass_text(text: &str, force_rtl: bool) -> String {
    text.lines()
        .map(|line| {
            let escaped = line.replace('{', "\\{").replace('}', "\\}");
            if force_rtl && contains_rtl(&escaped) && !escaped.starts_with('\u{202B}') {
                format!("\u{202B}{escaped}\u{202C}")
            } else {
                escaped
            }
        })
        .collect::<Vec<_>>()
        .join("\\N")
}

fn format_ass_time(ms: u64) -> String {
    let total_cs = ms / 10;
    let cs = total_cs % 100;
    let total_s = total_cs / 100;
    let s = total_s % 60;
    let total_m = total_s / 60;
    let m = total_m % 60;
    let h = total_m / 60;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}

fn format_srt_time(ms: u64) -> String {
    let millis = ms % 1000;
    let total_s = ms / 1000;
    let s = total_s % 60;
    let total_m = total_s / 60;
    let m = total_m % 60;
    let h = total_m / 60;
    format!("{h:02}:{m:02}:{s:02},{millis:03}")
}

/// Converts `#RRGGBB` into ASS `&HAABBGGRR` format.
fn hex_to_ass_color(hex: &str, alpha: u8) -> String {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return format!("&H{alpha:02X}{b:02X}{g:02X}{r:02X}");
    }
    format!("&H{alpha:02X}FFFFFF")
}

/// Escapes a file path for use inside an FFmpeg filtergraph parameter value (`ass='...'`).
pub fn escape_ffmpeg_filter_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut out = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ':' => out.push_str("\\:"),
            '\'' => out.push_str("\\'"),
            '[' => out.push_str("\\["),
            ']' => out.push_str("\\]"),
            ',' => out.push_str("\\,"),
            ';' => out.push_str("\\;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_srt_and_vtt_cues() {
        let srt = "1\n00:00:01,250 --> 00:00:03,500\nسلام دنیا\n\n2\n00:00:04,000 --> 00:00:06,000\nHello world\n";
        let path = Path::new("dummy.srt");
        let cues = parse_srt(srt, path).unwrap();
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].start_ms, 1250);
        assert_eq!(cues[0].end_ms, 3500);
        assert!(contains_rtl(&cues[0].text));

        let vtt = "WEBVTT\n\n00:01.500 --> 00:03.200 align:start\n<b>تست</b>\n";
        let vtt_cues = parse_vtt(vtt, Path::new("dummy.vtt")).unwrap();
        assert_eq!(vtt_cues.len(), 1);
        assert_eq!(vtt_cues[0].start_ms, 1500);
        assert_eq!(vtt_cues[0].end_ms, 3200);
        assert_eq!(vtt_cues[0].text, "تست");
    }

    #[test]
    fn generates_bilingual_srt_and_ass_with_rtl_markers() {
        let fa = vec![SubtitleCue {
            start_ms: 1000,
            end_ms: 3000,
            text: "سلام".into(),
        }];
        let en = vec![SubtitleCue {
            start_ms: 1000,
            end_ms: 3000,
            text: "Hello".into(),
        }];
        let srt = generate_bilingual_srt(&fa, &en, BilingualOrder::TranslatedTopOriginalBottom);
        assert!(srt.contains("سلام\nHello"));

        let ass = generate_ass_script(&fa, Some(&en), 1280, 720, &SubtitleStyle::default());
        assert!(ass.contains("Style: Primary,Vazirmatn"));
        assert!(ass.contains("Style: Secondary,Vazirmatn"));
        assert!(ass.contains("\u{202B}سلام\u{202C}"));
    }
}
