use opendub_core::Language;

pub struct UiStrings {
    pub app_title: &'static str,
    pub tab_main: &'static str,
    pub tab_advanced: &'static str,
    pub lang_toggle: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,

    pub section_inputs: &'static str,
    pub hint_drag_drop: &'static str,
    pub video_label: &'static str,
    pub dub_label: &'static str,
    pub pick_file: &'static str,
    pub clear_file: &'static str,
    pub no_file_selected: &'static str,

    pub optional_inputs_expander: &'static str,
    pub orig_audio_mode_label: &'static str,
    pub orig_audio_embedded_items: [&'static str; 3],
    pub embedded_track_label: &'static str,
    pub external_orig_audio_label: &'static str,
    pub sub_orig_label: &'static str,
    pub sub_trans_label: &'static str,
    pub sub_bilingual_label: &'static str,

    pub section_sync_audio: &'static str,
    pub sync_offset_label: &'static str,
    pub audio_mode_label: &'static str,
    pub audio_modes: [&'static str; 3],
    pub short_tail_label: &'static str,
    pub short_tail_items: [&'static str; 2],
    pub orig_vol_label: &'static str,
    pub dub_vol_label: &'static str,
    pub fade_ms_label: &'static str,
    pub prevent_clipping_label: &'static str,
    pub loudnorm_label: &'static str,

    pub section_sub_output: &'static str,
    pub sub_mode_label: &'static str,
    pub sub_modes: [&'static str; 4],
    pub sub_embed_label: &'static str,
    pub sub_embeds: [&'static str; 2],
    pub format_label: &'static str,
    pub quality_label: &'static str,
    pub quality_items: [&'static str; 4],
    pub save_path_label: &'static str,
    pub choose_save_path: &'static str,

    pub section_progress: &'static str,
    pub start_btn: &'static str,
    pub cancel_btn: &'static str,
    pub open_folder_btn: &'static str,
    pub elapsed_label: &'static str,
    pub eta_label: &'static str,
    pub speed_label: &'static str,
    pub size_label: &'static str,

    pub adv_encoding_title: &'static str,
    pub video_codec_label: &'static str,
    pub video_codecs: [&'static str; 5],
    pub resolution_label: &'static str,
    pub resolutions: [&'static str; 5],
    pub video_bitrate_label: &'static str,
    pub audio_codec_label: &'static str,
    pub audio_codecs: [&'static str; 5],
    pub audio_bitrate_label: &'static str,
    pub sample_rate_label: &'static str,
    pub sample_rates: [&'static str; 3],

    pub adv_subtitle_title: &'static str,
    pub sub_font_label: &'static str,
    pub sub_size_label: &'static str,
    pub sub_primary_color_label: &'static str,
    pub sub_secondary_color_label: &'static str,
    pub sub_back_color_label: &'static str,
    pub sub_bg_label: &'static str,
    pub sub_bgs: [&'static str; 3],
    pub sub_pos_label: &'static str,
    pub sub_positions: [&'static str; 3],
    pub sub_order_label: &'static str,
    pub sub_orders: [&'static str; 2],
    pub sub_force_rtl_label: &'static str,
    pub sub_bold_label: &'static str,

    pub adv_tools_title: &'static str,
    pub ffmpeg_path_label: &'static str,
    pub ffprobe_path_label: &'static str,
    pub apply_tools_btn: &'static str,
    pub auto_detect_placeholder: &'static str,
}

pub fn strings(lang: Language) -> UiStrings {
    match lang {
        Language::Fa => UiStrings {
            app_title: "استودیو ویدیو اوپن‌داب",
            tab_main: "پردازش اصلی",
            tab_advanced: "تنظیمات پیشرفته",
            lang_toggle: "English",
            theme_dark: "تم تاریک",
            theme_light: "تم روشن",

            section_inputs: "۱. فایل‌های ورودی",
            hint_drag_drop: "می‌توانید فایل‌های ویدیو، صوت دوبله یا زیرنویس را مستقیم روی پنجره بکشید و رها کنید.",
            video_label: "ویدیوی اصلی (اجباری)",
            dub_label: "صدای دوبله‌شده (اجباری)",
            pick_file: "انتخاب فایل",
            clear_file: "پاک کردن",
            no_file_selected: "فایلی انتخاب نشده است",

            optional_inputs_expander: "ورودی‌های اختیاری (صدای اصلی جداگانه و زیرنویس‌ها)",
            orig_audio_mode_label: "منبع صدای اصلی:",
            orig_audio_embedded_items: [
                "استفاده از صدای داخلی ویدیو",
                "استفاده از فایل صوتی جداگانه",
                "بدون صدای اصلی",
            ],
            embedded_track_label: "ترک صوتی داخل ویدیو:",
            external_orig_audio_label: "فایل صدای اصلی جداگانه:",
            sub_orig_label: "زیرنویس زبان اصلی (SRT/VTT):",
            sub_trans_label: "زیرنویس ترجمه‌شده (SRT/VTT):",
            sub_bilingual_label: "فایل آماده زیرنویس دوزبانه (اختیاری):",

            section_sync_audio: "۲. هماهنگ‌سازی و حالت صدا",
            sync_offset_label: "تنظیم Sync Offset (میلی‌ثانیه):",
            audio_mode_label: "حالت صوتی خروجی:",
            audio_modes: [
                "جایگزینی صدای دوبله",
                "ترکیب صدای اصلی و دوبله",
                "ترک‌های صوتی مستقل (قابل انتخاب در پخش‌کننده)",
            ],
            short_tail_label: "اگر دوبله کوتاه‌تر از ویدیو بود:",
            short_tail_items: [
                "ایجاد سکوت تا انتهای ویدیو",
                "پخش ادامه صدای اصلی پس از دوبله",
            ],
            orig_vol_label: "بلندی صدای اصلی (%):",
            dub_vol_label: "بلندی صدای دوبله (%):",
            fade_ms_label: "نرم‌شدن ابتدا/انتها Fade (میلی‌ثانیه):",
            prevent_clipping_label: "جلوگیری خودکار از Clipping (Limiter)",
            loudnorm_label: "هم‌سطح‌سازی استاندارد صدا (EBU R128)",

            section_sub_output: "۳. زیرنویس و تنظیمات خروجی",
            sub_mode_label: "وضعیت زیرنویس:",
            sub_modes: [
                "بدون زیرنویس",
                "زیرنویس زبان اصلی",
                "زیرنویس ترجمه‌شده",
                "زیرنویس دوزبانه",
            ],
            sub_embed_label: "روش درج زیرنویس:",
            sub_embeds: [
                "زیرنویس نرم (Soft - قابل خاموش/روشن)",
                "چسبیده روی تصویر (Hardcoded)",
            ],
            format_label: "فرمت خروجی:",
            quality_label: "کیفیت خروجی:",
            quality_items: [
                "حفظ کیفیت اصلی (Stream Copy در صورت امکان)",
                "کیفیت بالا (رمزگذاری مجدد)",
                "متعادل",
                "حجم کم",
            ],
            save_path_label: "مسیر ذخیره خروجی:",
            choose_save_path: "انتخاب مسیر",

            section_progress: "۴. پردازش و وضعیت خروجی",
            start_btn: "شروع پردازش",
            cancel_btn: "لغو پردازش",
            open_folder_btn: "باز کردن پوشه خروجی",
            elapsed_label: "زمان سپری‌شده",
            eta_label: "زمان باقی‌مانده تقریبی",
            speed_label: "سرعت پردازش",
            size_label: "حجم خروجی",

            adv_encoding_title: "کدک تصویر، صدا و رزولوشن",
            video_codec_label: "کدک تصویر:",
            video_codecs: [
                "خودکار / Stream Copy",
                "H.264 (AVC)",
                "H.265 (HEVC)",
                "VP9 (WebM/MKV)",
                "AV1 (SVT-AV1)",
            ],
            resolution_label: "رزولوشن خروجی:",
            resolutions: [
                "اصلی بدون تغییر",
                "4K (2160p)",
                "Full HD (1080p)",
                "HD (720p)",
                "SD (480p)",
            ],
            video_bitrate_label: "بیت‌ریت تصویر سفارشی (kbps، صفر = خودکار/CRF):",
            audio_codec_label: "کدک صوتی:",
            audio_codecs: [
                "خودکار (AAC / Opus)",
                "AAC",
                "Opus",
                "MP3",
                "FLAC (بدون افت)",
            ],
            audio_bitrate_label: "بیت‌ریت صوتی (kbps، صفر = پیش‌فرض):",
            sample_rate_label: "نرخ نمونه‌برداری صدا:",
            sample_rates: ["خودکار (۴۸ یا ۴۴.۱ kHz)", "48000 Hz", "44100 Hz"],

            adv_subtitle_title: "ظاهر زیرنویس (Hardcoded و فارسی RTL)",
            sub_font_label: "فونت زیرنویس:",
            sub_size_label: "اندازه فونت:",
            sub_primary_color_label: "رنگ متن اصلی / ترجمه:",
            sub_secondary_color_label: "رنگ متن دوم (دوزبانه):",
            sub_back_color_label: "رنگ پس‌زمینه / حاشیه:",
            sub_bg_label: "سبک پس‌زمینه:",
            sub_bgs: ["کادر نیمه‌شفاف", "کادر تمام‌مات", "فقط حاشیه و سایه"],
            sub_pos_label: "موقعیت روی تصویر:",
            sub_positions: ["پایین تصویر", "وسط تصویر", "بالای تصویر"],
            sub_order_label: "ترتیب زبان در زیرنویس دوزبانه:",
            sub_orders: [
                "ترجمه در بالا / اصلی در پایین",
                "اصلی در بالا / ترجمه در پایین",
            ],
            sub_force_rtl_label: "پشتیبانی اجباری جهت راست‌به‌چپ فارسی (RTL)",
            sub_bold_label: "ضخیم (Bold)",

            adv_tools_title: "مسیر ابزارهای FFmpeg و FFprobe",
            ffmpeg_path_label: "مسیر FFmpeg (اختیاری):",
            ffprobe_path_label: "مسیر FFprobe (اختیاری):",
            apply_tools_btn: "بررسی و اعمال مسیر ابزارها",
            auto_detect_placeholder: "تشخیص خودکار از سیستم یا بسته همراه",
        },
        Language::En => UiStrings {
            app_title: "OpenDub Video Studio",
            tab_main: "Main Studio",
            tab_advanced: "Advanced Settings",
            lang_toggle: "فارسی",
            theme_dark: "Dark Theme",
            theme_light: "Light Theme",

            section_inputs: "1. Input Media Files",
            hint_drag_drop: "You can drag and drop video, dubbed audio, or subtitle files directly onto the window.",
            video_label: "Main Video (Required)",
            dub_label: "Dubbed Audio (Required)",
            pick_file: "Browse",
            clear_file: "Clear",
            no_file_selected: "No file selected",

            optional_inputs_expander: "Optional Inputs (External Original Audio & Subtitles)",
            orig_audio_mode_label: "Original Audio Source:",
            orig_audio_embedded_items: [
                "Use Embedded Audio from Video",
                "Use External Original Audio File",
                "No Original Audio",
            ],
            embedded_track_label: "Embedded Video Audio Track:",
            external_orig_audio_label: "External Original Audio File:",
            sub_orig_label: "Original Language Subtitle (SRT/VTT):",
            sub_trans_label: "Translated Subtitle (SRT/VTT):",
            sub_bilingual_label: "Pre-merged Bilingual Subtitle (Optional):",

            section_sync_audio: "2. Synchronization & Audio Mode",
            sync_offset_label: "Sync Offset (ms):",
            audio_mode_label: "Audio Output Mode:",
            audio_modes: [
                "Replace Original Audio",
                "Mix Original + Dubbed Audio",
                "Independent Selectable Audio Tracks",
            ],
            short_tail_label: "When dub is shorter than video:",
            short_tail_items: [
                "Pad remainder with silence",
                "Resume original audio after dub",
            ],
            orig_vol_label: "Original Audio Volume (%):",
            dub_vol_label: "Dubbed Audio Volume (%):",
            fade_ms_label: "Fade In/Out (ms):",
            prevent_clipping_label: "Prevent Audio Clipping (Lookahead Limiter)",
            loudnorm_label: "Normalize Loudness (EBU R128)",

            section_sub_output: "3. Subtitles & Output",
            sub_mode_label: "Subtitle Mode:",
            sub_modes: [
                "No Subtitles",
                "Original Language",
                "Translated",
                "Bilingual",
            ],
            sub_embed_label: "Subtitle Embedding:",
            sub_embeds: [
                "Soft Subtitle (Toggleable Track)",
                "Hardcoded (Burned onto Video)",
            ],
            format_label: "Output Format:",
            quality_label: "Output Quality:",
            quality_items: [
                "Preserve Original (Stream Copy when possible)",
                "High Quality (Re-encode)",
                "Balanced",
                "Compact Size",
            ],
            save_path_label: "Save Output Path:",
            choose_save_path: "Save As",

            section_progress: "4. Processing & Status",
            start_btn: "Start Processing",
            cancel_btn: "Cancel",
            open_folder_btn: "Open Output Folder",
            elapsed_label: "Elapsed",
            eta_label: "Estimated Remaining",
            speed_label: "Speed",
            size_label: "Output Size",

            adv_encoding_title: "Video/Audio Codecs & Resolution",
            video_codec_label: "Video Codec:",
            video_codecs: [
                "Auto / Stream Copy",
                "H.264 (AVC)",
                "H.265 (HEVC)",
                "VP9 (WebM/MKV)",
                "AV1 (SVT-AV1)",
            ],
            resolution_label: "Target Resolution:",
            resolutions: [
                "Original (Unchanged)",
                "4K (2160p)",
                "Full HD (1080p)",
                "HD (720p)",
                "SD (480p)",
            ],
            video_bitrate_label: "Custom Video Bitrate (kbps, 0 = Auto/CRF):",
            audio_codec_label: "Audio Codec:",
            audio_codecs: ["Auto (AAC / Opus)", "AAC", "Opus", "MP3", "FLAC (Lossless)"],
            audio_bitrate_label: "Audio Bitrate (kbps, 0 = Default):",
            sample_rate_label: "Audio Sample Rate:",
            sample_rates: ["Auto (48 or 44.1 kHz)", "48000 Hz", "44100 Hz"],

            adv_subtitle_title: "Subtitle Styling (Hardcoded & Persian RTL)",
            sub_font_label: "Font Family:",
            sub_size_label: "Font Size:",
            sub_primary_color_label: "Primary / Translated Text Color:",
            sub_secondary_color_label: "Secondary Bilingual Text Color:",
            sub_back_color_label: "Background / Outline Color:",
            sub_bg_label: "Background Style:",
            sub_bgs: ["Translucent Box", "Opaque Box", "Outline & Shadow Only"],
            sub_pos_label: "Vertical Position:",
            sub_positions: ["Bottom", "Middle", "Top"],
            sub_order_label: "Bilingual Line Order:",
            sub_orders: [
                "Translated Top / Original Bottom",
                "Original Top / Translated Bottom",
            ],
            sub_force_rtl_label: "Enforce Persian/Arabic RTL Bidi Markers",
            sub_bold_label: "Bold Font",

            adv_tools_title: "FFmpeg & FFprobe Binary Paths",
            ffmpeg_path_label: "FFmpeg Path (Optional):",
            ffprobe_path_label: "FFprobe Path (Optional):",
            apply_tools_btn: "Verify & Apply Tool Paths",
            auto_detect_placeholder: "Auto-detected from system or bundle",
        },
    }
}

pub fn format_duration_ms(ms: u64) -> String {
    let total_s = ms / 1000;
    let h = total_s / 3600;
    let m = (total_s % 3600) / 60;
    let s = total_s % 60;
    let rem_ms = ms % 1000;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}.{:02}", rem_ms / 10)
    } else {
        format!("{m:02}:{s:02}.{:02}", rem_ms / 10)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
