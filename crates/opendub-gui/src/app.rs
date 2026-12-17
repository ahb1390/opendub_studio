use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;

use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ColorButton, CssProvider,
    DropDown, DropTarget, Entry, Expander, HeaderBar, Label, Orientation, ProgressBar,
    ScrolledWindow, Settings, SpinButton, Stack, StackSwitcher, StringList, TextDirection, Widget,
    Window, gdk, gio, glib,
};
use opendub_core::{
    AudioCodec, AudioMode, BilingualOrder, CancelToken, EngineError, JobConfig, JobReport,
    Language, MediaProbe, OpenDubEngine, OriginalAudioSource, OutputFormat, ProcessingStage,
    ProgressUpdate, QualityPreset, ShortDubTailPolicy, SubtitleBackground, SubtitleEmbedMode,
    SubtitlePosition, SubtitleSourceMode, TargetResolution, ToolOverrides, VideoCodec,
    VideoProcessingMode, list_available_fonts,
};

use crate::dialogs::{
    DroppedRole, FilePickerKind, classify_dropped_path, hex_to_rgba, open_file_picker, rgba_to_hex,
};
use crate::i18n::{format_bytes, format_duration_ms, strings};

enum WorkerEvent {
    Progress(ProgressUpdate),
    Finished(Result<JobReport, EngineError>),
}

struct AppState {
    lang: Language,
    dark_theme: bool,
    updating_ui: bool,
    is_running: bool,
    stage: ProcessingStage,

    engine: Option<OpenDubEngine>,
    tool_error: Option<String>,
    tool_overrides: ToolOverrides,

    video_path: Option<PathBuf>,
    video_probe: Option<MediaProbe>,
    dub_path: Option<PathBuf>,
    dub_probe: Option<MediaProbe>,
    external_orig_path: Option<PathBuf>,
    external_orig_probe: Option<MediaProbe>,

    sub_orig_path: Option<PathBuf>,
    sub_trans_path: Option<PathBuf>,
    sub_bi_path: Option<PathBuf>,

    output_path: Option<PathBuf>,
    output_user_customized: bool,
    last_completed_output: Option<PathBuf>,

    cancel_token: Option<CancelToken>,
    fonts: Vec<String>,
}

impl AppState {
    fn new() -> Self {
        let overrides = ToolOverrides::default();
        let (engine, tool_error) = match OpenDubEngine::discover(&overrides) {
            Ok(e) => (Some(e), None),
            Err(err) => {
                let msg = err.localized_message(Language::Fa);
                (None, Some(msg))
            }
        };
        let fonts = list_available_fonts();
        Self {
            lang: Language::Fa,
            dark_theme: true,
            updating_ui: false,
            is_running: false,
            stage: ProcessingStage::Ready,
            engine,
            tool_error,
            tool_overrides: overrides,
            video_path: None,
            video_probe: None,
            dub_path: None,
            dub_probe: None,
            external_orig_path: None,
            external_orig_probe: None,
            sub_orig_path: None,
            sub_trans_path: None,
            sub_bi_path: None,
            output_path: None,
            output_user_customized: false,
            last_completed_output: None,
            cancel_token: None,
            fonts,
        }
    }
}

#[derive(Clone)]
struct UiHandles {
    window: ApplicationWindow,
    root_box: GtkBox,
    stack: Stack,
    lang_btn: Button,
    theme_btn: Button,

    // Inputs card
    sec_inputs_lbl: Label,
    hint_dnd_lbl: Label,
    video_title_lbl: Label,
    video_row: GtkBox,
    video_path_lbl: Label,
    video_meta_lbl: Label,
    video_pick_btn: Button,
    video_clear_btn: Button,

    dub_title_lbl: Label,
    dub_row: GtkBox,
    dub_path_lbl: Label,
    dub_meta_lbl: Label,
    dub_pick_btn: Button,
    dub_clear_btn: Button,

    opt_expander: Expander,
    orig_src_lbl: Label,
    orig_src_dd: DropDown,
    embedded_track_row: GtkBox,
    embedded_track_lbl: Label,
    embedded_track_dd: DropDown,
    ext_orig_row: GtkBox,
    ext_orig_lbl: Label,
    ext_orig_path_lbl: Label,
    ext_orig_pick_btn: Button,

    sub_orig_lbl: Label,
    sub_orig_path_lbl: Label,
    sub_orig_pick_btn: Button,
    sub_orig_clear_btn: Button,

    sub_trans_lbl: Label,
    sub_trans_path_lbl: Label,
    sub_trans_pick_btn: Button,
    sub_trans_clear_btn: Button,

    sub_bi_lbl: Label,
    sub_bi_path_lbl: Label,
    sub_bi_pick_btn: Button,
    sub_bi_clear_btn: Button,

    // Sync & Audio card
    sec_sync_lbl: Label,
    plan_banner_lbl: Label,
    mode_banner_lbl: Label,
    advisory_banner_lbl: Label,

    sync_offset_lbl: Label,
    sync_offset_spin: SpinButton,
    audio_mode_lbl: Label,
    audio_mode_dd: DropDown,

    short_tail_row: GtkBox,
    short_tail_lbl: Label,
    short_tail_dd: DropDown,

    mix_box: GtkBox,
    orig_vol_lbl: Label,
    orig_vol_spin: SpinButton,
    dub_vol_lbl: Label,
    dub_vol_spin: SpinButton,
    fade_ms_lbl: Label,
    fade_ms_spin: SpinButton,
    prevent_clipping_chk: CheckButton,
    loudnorm_chk: CheckButton,

    // Subtitle & Output card
    sec_sub_out_lbl: Label,
    sub_mode_lbl: Label,
    sub_mode_dd: DropDown,
    sub_embed_row: GtkBox,
    sub_embed_lbl: Label,
    sub_embed_dd: DropDown,
    format_lbl: Label,
    format_dd: DropDown,
    quality_lbl: Label,
    quality_dd: DropDown,
    save_path_lbl: Label,
    save_path_entry: Entry,
    save_pick_btn: Button,

    // Progress card
    sec_progress_lbl: Label,
    start_btn: Button,
    cancel_btn: Button,
    open_folder_btn: Button,
    progress_bar: ProgressBar,
    stage_badge_lbl: Label,
    metrics_lbl: Label,
    result_banner_lbl: Label,

    // Advanced tab
    adv_enc_title_lbl: Label,
    vcodec_lbl: Label,
    vcodec_dd: DropDown,
    res_lbl: Label,
    res_dd: DropDown,
    vbitrate_lbl: Label,
    vbitrate_spin: SpinButton,
    acodec_lbl: Label,
    acodec_dd: DropDown,
    abitrate_lbl: Label,
    abitrate_spin: SpinButton,
    sr_lbl: Label,
    sr_dd: DropDown,

    adv_sub_title_lbl: Label,
    sub_font_lbl: Label,
    sub_font_dd: DropDown,
    sub_size_lbl: Label,
    sub_size_spin: SpinButton,
    sub_pcolor_lbl: Label,
    #[allow(deprecated)]
    sub_pcolor_btn: ColorButton,
    sub_scolor_lbl: Label,
    #[allow(deprecated)]
    sub_scolor_btn: ColorButton,
    sub_bcolor_lbl: Label,
    #[allow(deprecated)]
    sub_bcolor_btn: ColorButton,
    sub_bg_lbl: Label,
    sub_bg_dd: DropDown,
    sub_pos_lbl: Label,
    sub_pos_dd: DropDown,
    sub_order_lbl: Label,
    sub_order_dd: DropDown,
    sub_rtl_chk: CheckButton,
    sub_bold_chk: CheckButton,

    adv_tools_title_lbl: Label,
    ffmpeg_lbl: Label,
    ffmpeg_entry: Entry,
    ffprobe_lbl: Label,
    ffprobe_entry: Entry,
    apply_tools_btn: Button,
    tools_status_lbl: Label,
}

#[allow(deprecated)]
pub fn build_ui(app: &Application, initial_video: Option<PathBuf>) {
    let state = Rc::new(RefCell::new(AppState::new()));

    // Apply initial Persian RTL direction and dark theme.
    Widget::set_default_direction(TextDirection::Rtl);
    if let Some(settings) = Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true);
    }

    let css = CssProvider::new();
    css.load_from_data(include_str!("style.css"));
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let stack = Stack::builder()
        .transition_type(gtk4::StackTransitionType::SlideLeftRight)
        .build();
    let stack_switcher = StackSwitcher::builder().stack(&stack).build();

    let lang_btn = Button::with_label("English");
    let theme_btn = Button::with_label("تم روشن");

    let header = HeaderBar::builder().show_title_buttons(true).build();
    header.set_title_widget(Some(&stack_switcher));
    header.pack_end(&lang_btn);
    header.pack_end(&theme_btn);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("استودیو ویدیو اوپن‌داب")
        .default_width(960)
        .default_height(820)
        .icon_name("opendub-video-studio")
        .build();
    window.set_titlebar(Some(&header));

    let root_box = GtkBox::new(Orientation::Vertical, 0);
    root_box.append(&stack);
    window.set_child(Some(&root_box));

    // --- MAIN PAGE ---
    let main_scroll = ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .build();
    let main_container = GtkBox::new(Orientation::Vertical, 14);
    main_container.set_margin_top(16);
    main_container.set_margin_bottom(20);
    main_container.set_margin_start(20);
    main_container.set_margin_end(20);
    main_scroll.set_child(Some(&main_container));

    // Card 1: Inputs
    let inputs_card = make_card();
    let sec_inputs_lbl = make_section_label();
    let hint_dnd_lbl = Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["muted-meta"])
        .build();
    inputs_card.append(&sec_inputs_lbl);
    inputs_card.append(&hint_dnd_lbl);

    let video_title_lbl = Label::builder()
        .xalign(0.0)
        .css_classes(["section-title"])
        .build();
    let (video_row, video_path_lbl, video_meta_lbl, video_pick_btn, video_clear_btn) =
        make_file_drop_row();
    inputs_card.append(&video_title_lbl);
    inputs_card.append(&video_row);

    let dub_title_lbl = Label::builder()
        .xalign(0.0)
        .css_classes(["section-title"])
        .build();
    let (dub_row, dub_path_lbl, dub_meta_lbl, dub_pick_btn, dub_clear_btn) = make_file_drop_row();
    inputs_card.append(&dub_title_lbl);
    inputs_card.append(&dub_row);

    // Optional inputs expander
    let opt_box = GtkBox::new(Orientation::Vertical, 10);
    opt_box.set_margin_top(8);
    let orig_src_lbl = Label::builder().xalign(0.0).build();
    let orig_src_dd = DropDown::from_strings(&["", "", ""]);
    opt_box.append(&make_labeled_row(&orig_src_lbl, &orig_src_dd));

    let embedded_track_lbl = Label::builder().xalign(0.0).build();
    let embedded_track_dd = DropDown::from_strings(&["0: Auto"]);
    let embedded_track_row = make_labeled_row(&embedded_track_lbl, &embedded_track_dd);
    opt_box.append(&embedded_track_row);

    let ext_orig_lbl = Label::builder().xalign(0.0).build();
    let ext_orig_path_lbl = Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk4::pango::EllipsizeMode::Middle)
        .build();
    let ext_orig_pick_btn = Button::new();
    let ext_orig_row = GtkBox::new(Orientation::Horizontal, 8);
    ext_orig_row.append(&ext_orig_lbl);
    ext_orig_row.append(&ext_orig_path_lbl);
    ext_orig_row.append(&ext_orig_pick_btn);
    ext_orig_row.set_visible(false);
    opt_box.append(&ext_orig_row);

    let (sub_orig_row, sub_orig_lbl, sub_orig_path_lbl, sub_orig_pick_btn, sub_orig_clear_btn) =
        make_compact_picker_row();
    let (sub_trans_row, sub_trans_lbl, sub_trans_path_lbl, sub_trans_pick_btn, sub_trans_clear_btn) =
        make_compact_picker_row();
    let (sub_bi_row, sub_bi_lbl, sub_bi_path_lbl, sub_bi_pick_btn, sub_bi_clear_btn) =
        make_compact_picker_row();
    opt_box.append(&sub_orig_row);
    opt_box.append(&sub_trans_row);
    opt_box.append(&sub_bi_row);

    let opt_expander = Expander::builder().child(&opt_box).build();
    inputs_card.append(&opt_expander);
    main_container.append(&inputs_card);

    // Card 2: Sync & Audio
    let sync_card = make_card();
    let sec_sync_lbl = make_section_label();
    let plan_banner_lbl = Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["badge-info"])
        .visible(false)
        .build();
    let mode_banner_lbl = Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["badge-ok"])
        .visible(false)
        .build();
    let advisory_banner_lbl = Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["badge-warn"])
        .visible(false)
        .build();

    let sync_offset_lbl = Label::builder().xalign(0.0).build();
    let sync_offset_spin = SpinButton::with_range(-3_600_000.0, 3_600_000.0, 50.0);
    sync_offset_spin.set_value(0.0);
    let offset_quick_box = GtkBox::new(Orientation::Horizontal, 6);
    for (lbl, delta) in [
        ("-500", -500.0),
        ("-100", -100.0),
        ("0", 0.0),
        ("+100", 100.0),
        ("+500", 500.0),
    ] {
        let b = Button::with_label(lbl);
        let spin_c = sync_offset_spin.clone();
        b.connect_clicked(move |_| {
            if delta == 0.0 {
                spin_c.set_value(0.0);
            } else {
                spin_c.set_value(spin_c.value() + delta);
            }
        });
        offset_quick_box.append(&b);
    }
    let offset_ctrl_box = GtkBox::new(Orientation::Horizontal, 8);
    offset_ctrl_box.append(&sync_offset_spin);
    offset_ctrl_box.append(&offset_quick_box);

    let audio_mode_lbl = Label::builder().xalign(0.0).build();
    let audio_mode_dd = DropDown::from_strings(&["", "", ""]);

    let short_tail_lbl = Label::builder().xalign(0.0).build();
    let short_tail_dd = DropDown::from_strings(&["", ""]);
    let short_tail_row = make_labeled_row(&short_tail_lbl, &short_tail_dd);

    let mix_box = GtkBox::new(Orientation::Vertical, 8);
    mix_box.set_visible(false);
    let orig_vol_lbl = Label::builder().xalign(0.0).build();
    let orig_vol_spin = SpinButton::with_range(0.0, 200.0, 5.0);
    orig_vol_spin.set_value(25.0);
    let dub_vol_lbl = Label::builder().xalign(0.0).build();
    let dub_vol_spin = SpinButton::with_range(0.0, 200.0, 5.0);
    dub_vol_spin.set_value(100.0);
    let fade_ms_lbl = Label::builder().xalign(0.0).build();
    let fade_ms_spin = SpinButton::with_range(0.0, 5000.0, 25.0);
    fade_ms_spin.set_value(50.0);
    let prevent_clipping_chk = CheckButton::builder().active(true).build();
    let loudnorm_chk = CheckButton::builder().active(false).build();
    mix_box.append(&make_labeled_row(&orig_vol_lbl, &orig_vol_spin));
    mix_box.append(&make_labeled_row(&dub_vol_lbl, &dub_vol_spin));
    mix_box.append(&make_labeled_row(&fade_ms_lbl, &fade_ms_spin));
    mix_box.append(&prevent_clipping_chk);
    mix_box.append(&loudnorm_chk);

    sync_card.append(&sec_sync_lbl);
    sync_card.append(&plan_banner_lbl);
    sync_card.append(&mode_banner_lbl);
    sync_card.append(&advisory_banner_lbl);
    sync_card.append(&make_labeled_row(&sync_offset_lbl, &offset_ctrl_box));
    sync_card.append(&make_labeled_row(&audio_mode_lbl, &audio_mode_dd));
    sync_card.append(&short_tail_row);
    sync_card.append(&mix_box);
    main_container.append(&sync_card);

    // Card 3: Subtitles & Output
    let out_card = make_card();
    let sec_sub_out_lbl = make_section_label();
    let sub_mode_lbl = Label::builder().xalign(0.0).build();
    let sub_mode_dd = DropDown::from_strings(&["", "", "", ""]);
    let sub_embed_lbl = Label::builder().xalign(0.0).build();
    let sub_embed_dd = DropDown::from_strings(&["", ""]);
    let sub_embed_row = make_labeled_row(&sub_embed_lbl, &sub_embed_dd);
    sub_embed_row.set_visible(false);

    let format_lbl = Label::builder().xalign(0.0).build();
    let format_dd =
        DropDown::from_strings(&["MP4 (H.264 / AAC)", "MKV (Matroska)", "WebM (VP9 / Opus)"]);
    let quality_lbl = Label::builder().xalign(0.0).build();
    let quality_dd = DropDown::from_strings(&["", "", "", ""]);

    let save_path_lbl = Label::builder().xalign(0.0).build();
    let save_path_entry = Entry::builder().hexpand(true).build();
    let save_pick_btn = Button::new();
    let save_box = GtkBox::new(Orientation::Horizontal, 8);
    save_box.set_hexpand(true);
    save_box.append(&save_path_entry);
    save_box.append(&save_pick_btn);

    out_card.append(&sec_sub_out_lbl);
    out_card.append(&make_labeled_row(&sub_mode_lbl, &sub_mode_dd));
    out_card.append(&sub_embed_row);
    out_card.append(&make_labeled_row(&format_lbl, &format_dd));
    out_card.append(&make_labeled_row(&quality_lbl, &quality_dd));
    out_card.append(&make_labeled_row(&save_path_lbl, &save_box));
    main_container.append(&out_card);

    // Card 4: Progress & Actions
    let prog_card = make_card();
    let sec_progress_lbl = make_section_label();
    let action_row = GtkBox::new(Orientation::Horizontal, 10);
    let start_btn = Button::builder()
        .css_classes(["suggested-action", "primary-action"])
        .build();
    let cancel_btn = Button::builder()
        .css_classes(["destructive-action"])
        .sensitive(false)
        .build();
    let open_folder_btn = Button::builder().visible(false).build();
    let stage_badge_lbl = Label::builder()
        .css_classes(["badge-info"])
        .hexpand(true)
        .xalign(1.0)
        .build();
    action_row.append(&start_btn);
    action_row.append(&cancel_btn);
    action_row.append(&open_folder_btn);
    action_row.append(&stage_badge_lbl);

    let progress_bar = ProgressBar::builder().show_text(true).fraction(0.0).build();
    let metrics_lbl = Label::builder()
        .xalign(0.0)
        .css_classes(["muted-meta"])
        .build();
    let result_banner_lbl = Label::builder()
        .xalign(0.0)
        .wrap(true)
        .visible(false)
        .build();

    prog_card.append(&sec_progress_lbl);
    prog_card.append(&action_row);
    prog_card.append(&progress_bar);
    prog_card.append(&metrics_lbl);
    prog_card.append(&result_banner_lbl);
    main_container.append(&prog_card);

    // --- ADVANCED PAGE ---
    let adv_scroll = ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .build();
    let adv_container = GtkBox::new(Orientation::Vertical, 14);
    adv_container.set_margin_top(16);
    adv_container.set_margin_bottom(20);
    adv_container.set_margin_start(20);
    adv_container.set_margin_end(20);
    adv_scroll.set_child(Some(&adv_container));

    // Adv Encoding Card
    let adv_enc_card = make_card();
    let adv_enc_title_lbl = make_section_label();
    let vcodec_lbl = Label::builder().xalign(0.0).build();
    let vcodec_dd = DropDown::from_strings(&["", "", "", "", ""]);
    let res_lbl = Label::builder().xalign(0.0).build();
    let res_dd = DropDown::from_strings(&["", "", "", "", ""]);
    let vbitrate_lbl = Label::builder().xalign(0.0).build();
    let vbitrate_spin = SpinButton::with_range(0.0, 100_000.0, 250.0);
    let acodec_lbl = Label::builder().xalign(0.0).build();
    let acodec_dd = DropDown::from_strings(&["", "", "", "", ""]);
    let abitrate_lbl = Label::builder().xalign(0.0).build();
    let abitrate_spin = SpinButton::with_range(0.0, 1000.0, 32.0);
    let sr_lbl = Label::builder().xalign(0.0).build();
    let sr_dd = DropDown::from_strings(&["", "", ""]);

    adv_enc_card.append(&adv_enc_title_lbl);
    adv_enc_card.append(&make_labeled_row(&vcodec_lbl, &vcodec_dd));
    adv_enc_card.append(&make_labeled_row(&res_lbl, &res_dd));
    adv_enc_card.append(&make_labeled_row(&vbitrate_lbl, &vbitrate_spin));
    adv_enc_card.append(&make_labeled_row(&acodec_lbl, &acodec_dd));
    adv_enc_card.append(&make_labeled_row(&abitrate_lbl, &abitrate_spin));
    adv_enc_card.append(&make_labeled_row(&sr_lbl, &sr_dd));
    adv_container.append(&adv_enc_card);

    // Adv Subtitle Styling Card
    let adv_sub_card = make_card();
    let adv_sub_title_lbl = make_section_label();
    let sub_font_lbl = Label::builder().xalign(0.0).build();
    // Keep the owned font list alive while GTK copies the strings into the model.
    let fonts = state.borrow().fonts.clone();
    let font_refs: Vec<&str> = fonts.iter().map(String::as_str).collect();
    let sub_font_dd = DropDown::from_strings(&font_refs);
    let sub_size_lbl = Label::builder().xalign(0.0).build();
    let sub_size_spin = SpinButton::with_range(12.0, 72.0, 1.0);
    sub_size_spin.set_value(26.0);

    let sub_pcolor_lbl = Label::builder().xalign(0.0).build();
    let sub_pcolor_btn = ColorButton::with_rgba(&hex_to_rgba("#FFFFFF"));
    let sub_scolor_lbl = Label::builder().xalign(0.0).build();
    let sub_scolor_btn = ColorButton::with_rgba(&hex_to_rgba("#FFD54F"));
    let sub_bcolor_lbl = Label::builder().xalign(0.0).build();
    let sub_bcolor_btn = ColorButton::with_rgba(&hex_to_rgba("#000000"));

    let sub_bg_lbl = Label::builder().xalign(0.0).build();
    let sub_bg_dd = DropDown::from_strings(&["", "", ""]);
    let sub_pos_lbl = Label::builder().xalign(0.0).build();
    let sub_pos_dd = DropDown::from_strings(&["", "", ""]);
    let sub_order_lbl = Label::builder().xalign(0.0).build();
    let sub_order_dd = DropDown::from_strings(&["", ""]);
    let sub_rtl_chk = CheckButton::builder().active(true).build();
    let sub_bold_chk = CheckButton::builder().active(false).build();

    adv_sub_card.append(&adv_sub_title_lbl);
    adv_sub_card.append(&make_labeled_row(&sub_font_lbl, &sub_font_dd));
    adv_sub_card.append(&make_labeled_row(&sub_size_lbl, &sub_size_spin));
    adv_sub_card.append(&make_labeled_row(&sub_pcolor_lbl, &sub_pcolor_btn));
    adv_sub_card.append(&make_labeled_row(&sub_scolor_lbl, &sub_scolor_btn));
    adv_sub_card.append(&make_labeled_row(&sub_bcolor_lbl, &sub_bcolor_btn));
    adv_sub_card.append(&make_labeled_row(&sub_bg_lbl, &sub_bg_dd));
    adv_sub_card.append(&make_labeled_row(&sub_pos_lbl, &sub_pos_dd));
    adv_sub_card.append(&make_labeled_row(&sub_order_lbl, &sub_order_dd));
    adv_sub_card.append(&sub_rtl_chk);
    adv_sub_card.append(&sub_bold_chk);
    adv_container.append(&adv_sub_card);

    // Adv Tools Card
    let adv_tools_card = make_card();
    let adv_tools_title_lbl = make_section_label();
    let ffmpeg_lbl = Label::builder().xalign(0.0).build();
    let ffmpeg_entry = Entry::builder().hexpand(true).build();
    let ffprobe_lbl = Label::builder().xalign(0.0).build();
    let ffprobe_entry = Entry::builder().hexpand(true).build();
    let apply_tools_btn = Button::new();
    let tools_status_lbl = Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["muted-meta"])
        .build();

    adv_tools_card.append(&adv_tools_title_lbl);
    adv_tools_card.append(&make_labeled_row(&ffmpeg_lbl, &ffmpeg_entry));
    adv_tools_card.append(&make_labeled_row(&ffprobe_lbl, &ffprobe_entry));
    adv_tools_card.append(&apply_tools_btn);
    adv_tools_card.append(&tools_status_lbl);
    adv_container.append(&adv_tools_card);

    let main_stack_page = stack.add_titled(&main_scroll, Some("main"), "پردازش اصلی");
    let adv_stack_page = stack.add_titled(&adv_scroll, Some("advanced"), "تنظیمات پیشرفته");

    let ui = UiHandles {
        window: window.clone(),
        root_box,
        stack: stack.clone(),
        lang_btn: lang_btn.clone(),
        theme_btn: theme_btn.clone(),
        sec_inputs_lbl,
        hint_dnd_lbl,
        video_title_lbl,
        video_row,
        video_path_lbl,
        video_meta_lbl,
        video_pick_btn,
        video_clear_btn,
        dub_title_lbl,
        dub_row,
        dub_path_lbl,
        dub_meta_lbl,
        dub_pick_btn,
        dub_clear_btn,
        opt_expander,
        orig_src_lbl,
        orig_src_dd,
        embedded_track_row,
        embedded_track_lbl,
        embedded_track_dd,
        ext_orig_row,
        ext_orig_lbl,
        ext_orig_path_lbl,
        ext_orig_pick_btn,
        sub_orig_lbl,
        sub_orig_path_lbl,
        sub_orig_pick_btn,
        sub_orig_clear_btn,
        sub_trans_lbl,
        sub_trans_path_lbl,
        sub_trans_pick_btn,
        sub_trans_clear_btn,
        sub_bi_lbl,
        sub_bi_path_lbl,
        sub_bi_pick_btn,
        sub_bi_clear_btn,
        sec_sync_lbl,
        plan_banner_lbl,
        mode_banner_lbl,
        advisory_banner_lbl,
        sync_offset_lbl,
        sync_offset_spin,
        audio_mode_lbl,
        audio_mode_dd,
        short_tail_row,
        short_tail_lbl,
        short_tail_dd,
        mix_box,
        orig_vol_lbl,
        orig_vol_spin,
        dub_vol_lbl,
        dub_vol_spin,
        fade_ms_lbl,
        fade_ms_spin,
        prevent_clipping_chk,
        loudnorm_chk,
        sec_sub_out_lbl,
        sub_mode_lbl,
        sub_mode_dd,
        sub_embed_row,
        sub_embed_lbl,
        sub_embed_dd,
        format_lbl,
        format_dd,
        quality_lbl,
        quality_dd,
        save_path_lbl,
        save_path_entry,
        save_pick_btn,
        sec_progress_lbl,
        start_btn,
        cancel_btn,
        open_folder_btn,
        progress_bar,
        stage_badge_lbl,
        metrics_lbl,
        result_banner_lbl,
        adv_enc_title_lbl,
        vcodec_lbl,
        vcodec_dd,
        res_lbl,
        res_dd,
        vbitrate_lbl,
        vbitrate_spin,
        acodec_lbl,
        acodec_dd,
        abitrate_lbl,
        abitrate_spin,
        sr_lbl,
        sr_dd,
        adv_sub_title_lbl,
        sub_font_lbl,
        sub_font_dd,
        sub_size_lbl,
        sub_size_spin,
        sub_pcolor_lbl,
        sub_pcolor_btn,
        sub_scolor_lbl,
        sub_scolor_btn,
        sub_bcolor_lbl,
        sub_bcolor_btn,
        sub_bg_lbl,
        sub_bg_dd,
        sub_pos_lbl,
        sub_pos_dd,
        sub_order_lbl,
        sub_order_dd,
        sub_rtl_chk,
        sub_bold_chk,
        adv_tools_title_lbl,
        ffmpeg_lbl,
        ffmpeg_entry,
        ffprobe_lbl,
        ffprobe_entry,
        apply_tools_btn,
        tools_status_lbl,
    };

    // Apply initial localization & tool state.
    refresh_translations(&state, &ui, &main_stack_page, &adv_stack_page);

    // Theme toggle
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        let main_p = main_stack_page.clone();
        let adv_p = adv_stack_page.clone();
        ui.theme_btn.connect_clicked(move |_| {
            let new_dark = {
                let mut st = state_c.borrow_mut();
                st.dark_theme = !st.dark_theme;
                st.dark_theme
            };
            if let Some(settings) = Settings::default() {
                settings.set_gtk_application_prefer_dark_theme(new_dark);
            }
            refresh_translations(&state_c, &ui_c, &main_p, &adv_p);
        });
    }

    // Language / RTL toggle
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        let main_p = main_stack_page.clone();
        let adv_p = adv_stack_page.clone();
        ui.lang_btn.connect_clicked(move |_| {
            {
                let mut st = state_c.borrow_mut();
                st.lang = match st.lang {
                    Language::Fa => Language::En,
                    Language::En => Language::Fa,
                };
            }
            refresh_translations(&state_c, &ui_c, &main_p, &adv_p);
            refresh_plan_preview(&state_c, &ui_c);
        });
    }

    // Pick & clear Video
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.video_pick_btn.connect_clicked(move |_| {
            let lang = state_c.borrow().lang;
            let s = strings(lang);
            let win: Window = ui_c.window.clone().upcast();
            let st_in = state_c.clone();
            let ui_in = ui_c.clone();
            open_file_picker(
                &win,
                s.video_label,
                s.pick_file,
                s.cancel_btn,
                FilePickerKind::Video,
                None,
                move |path| set_video_file(&st_in, &ui_in, Some(path)),
            );
        });
    }
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.video_clear_btn.connect_clicked(move |_| {
            set_video_file(&state_c, &ui_c, None);
        });
    }

    // Pick & clear Dub Audio
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.dub_pick_btn.connect_clicked(move |_| {
            let lang = state_c.borrow().lang;
            let s = strings(lang);
            let win: Window = ui_c.window.clone().upcast();
            let st_in = state_c.clone();
            let ui_in = ui_c.clone();
            open_file_picker(
                &win,
                s.dub_label,
                s.pick_file,
                s.cancel_btn,
                FilePickerKind::Audio,
                None,
                move |path| set_dub_file(&st_in, &ui_in, Some(path)),
            );
        });
    }
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.dub_clear_btn.connect_clicked(move |_| {
            set_dub_file(&state_c, &ui_c, None);
        });
    }

    // Pick external original audio & subtitles
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.ext_orig_pick_btn.connect_clicked(move |_| {
            let lang = state_c.borrow().lang;
            let s = strings(lang);
            let win: Window = ui_c.window.clone().upcast();
            let st_in = state_c.clone();
            let ui_in = ui_c.clone();
            open_file_picker(
                &win,
                s.external_orig_audio_label,
                s.pick_file,
                s.cancel_btn,
                FilePickerKind::Audio,
                None,
                move |path| set_external_orig_file(&st_in, &ui_in, Some(path)),
            );
        });
    }
    wire_subtitle_picker(
        &state,
        &ui,
        &ui.sub_orig_pick_btn,
        &ui.sub_orig_clear_btn,
        SubtitleSlot::Original,
    );
    wire_subtitle_picker(
        &state,
        &ui,
        &ui.sub_trans_pick_btn,
        &ui.sub_trans_clear_btn,
        SubtitleSlot::Translated,
    );
    wire_subtitle_picker(
        &state,
        &ui,
        &ui.sub_bi_pick_btn,
        &ui.sub_bi_clear_btn,
        SubtitleSlot::Bilingual,
    );

    // Save As dialog
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.save_pick_btn.connect_clicked(move |_| {
            let lang = state_c.borrow().lang;
            let s = strings(lang);
            let win: Window = ui_c.window.clone().upcast();
            let suggested = PathBuf::from(ui_c.save_path_entry.text().as_str())
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string());
            let st_in = state_c.clone();
            let ui_in = ui_c.clone();
            open_file_picker(
                &win,
                s.save_path_label,
                s.choose_save_path,
                s.cancel_btn,
                FilePickerKind::SaveOutput,
                suggested.as_deref(),
                move |path| {
                    {
                        let mut st = st_in.borrow_mut();
                        st.output_user_customized = true;
                        st.output_path = Some(path.clone());
                    }
                    ui_in.save_path_entry.set_text(&path.to_string_lossy());
                    refresh_plan_preview(&st_in, &ui_in);
                },
            );
        });
    }

    // Drag & Drop controller on main window
    {
        let drop_target = DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let state_c = state.clone();
        let ui_c = ui.clone();
        drop_target.connect_drop(move |_target, value, _x, _y| {
            if let Ok(file_list) = value.get::<gdk::FileList>() {
                for file in file_list.files() {
                    if let Some(path) = file.path() {
                        match classify_dropped_path(&path) {
                            DroppedRole::Video => set_video_file(&state_c, &ui_c, Some(path)),
                            DroppedRole::Audio => set_dub_file(&state_c, &ui_c, Some(path)),
                            DroppedRole::Subtitle => {
                                set_subtitle_file(
                                    &state_c,
                                    &ui_c,
                                    SubtitleSlot::Translated,
                                    Some(path),
                                );
                                if ui_c.sub_mode_dd.selected() == 0 {
                                    ui_c.sub_mode_dd.set_selected(2);
                                }
                            }
                            DroppedRole::Unknown => {}
                        }
                    }
                }
                true
            } else {
                false
            }
        });
        window.add_controller(drop_target);
    }

    // Reactive UI changes -> visibility & plan refresh
    connect_plan_triggers(&state, &ui);

    // Apply custom FFmpeg / FFprobe paths
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.apply_tools_btn.connect_clicked(move |_| {
            let ff = ui_c.ffmpeg_entry.text().trim().to_string();
            let fp = ui_c.ffprobe_entry.text().trim().to_string();
            let overrides = ToolOverrides {
                ffmpeg_path: if ff.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(ff))
                },
                ffprobe_path: if fp.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(fp))
                },
            };
            {
                let mut st = state_c.borrow_mut();
                st.tool_overrides = overrides.clone();
                let lang = st.lang;
                match OpenDubEngine::discover(&overrides) {
                    Ok(eng) => {
                        st.engine = Some(eng);
                        st.tool_error = None;
                    }
                    Err(err) => {
                        st.engine = None;
                        st.tool_error = Some(err.localized_message(lang));
                    }
                }
            }
            update_tools_status_label(&state_c, &ui_c);
            refresh_plan_preview(&state_c, &ui_c);
        });
    }

    // Start processing
    {
        let state_c = state.clone();
        let ui_c = ui.clone();
        ui.start_btn.connect_clicked(move |_| {
            start_processing(&state_c, &ui_c);
        });
    }

    // Cancel processing
    {
        let state_c = state.clone();
        ui.cancel_btn.connect_clicked(move |_| {
            if let Some(ref token) = state_c.borrow().cancel_token {
                token.cancel();
            }
        });
    }

    // Open output folder
    {
        let state_c = state.clone();
        ui.open_folder_btn.connect_clicked(move |_| {
            if let Some(ref out) = state_c.borrow().last_completed_output {
                let folder = out.parent().unwrap_or_else(|| Path::new("."));
                let uri = gio::File::for_path(folder).uri();
                let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
            }
        });
    }

    if let Some(v) = initial_video {
        set_video_file(&state, &ui, Some(v));
    }
    update_tools_status_label(&state, &ui);
    window.present();
}

#[derive(Clone, Copy)]
enum SubtitleSlot {
    Original,
    Translated,
    Bilingual,
}

fn wire_subtitle_picker(
    state: &Rc<RefCell<AppState>>,
    ui: &UiHandles,
    pick_btn: &Button,
    clear_btn: &Button,
    slot: SubtitleSlot,
) {
    let state_c = state.clone();
    let ui_c = ui.clone();
    pick_btn.connect_clicked(move |_| {
        let lang = state_c.borrow().lang;
        let s = strings(lang);
        let title = match slot {
            SubtitleSlot::Original => s.sub_orig_label,
            SubtitleSlot::Translated => s.sub_trans_label,
            SubtitleSlot::Bilingual => s.sub_bilingual_label,
        };
        let win: Window = ui_c.window.clone().upcast();
        let st_in = state_c.clone();
        let ui_in = ui_c.clone();
        open_file_picker(
            &win,
            title,
            s.pick_file,
            s.cancel_btn,
            FilePickerKind::Subtitle,
            None,
            move |path| set_subtitle_file(&st_in, &ui_in, slot, Some(path)),
        );
    });

    let state_c2 = state.clone();
    let ui_c2 = ui.clone();
    clear_btn.connect_clicked(move |_| {
        set_subtitle_file(&state_c2, &ui_c2, slot, None);
    });
}

fn connect_plan_triggers(state: &Rc<RefCell<AppState>>, ui: &UiHandles) {
    let hook_dd = |dd: &DropDown| {
        let st = state.clone();
        let u = ui.clone();
        dd.connect_selected_notify(move |_| {
            if st.borrow().updating_ui {
                return;
            }
            sync_visibility_and_default_output(&st, &u);
            refresh_plan_preview(&st, &u);
        });
    };

    hook_dd(&ui.orig_src_dd);
    hook_dd(&ui.embedded_track_dd);
    hook_dd(&ui.audio_mode_dd);
    hook_dd(&ui.short_tail_dd);
    hook_dd(&ui.sub_mode_dd);
    hook_dd(&ui.sub_embed_dd);
    hook_dd(&ui.format_dd);
    hook_dd(&ui.quality_dd);
    hook_dd(&ui.vcodec_dd);
    hook_dd(&ui.res_dd);
    hook_dd(&ui.acodec_dd);
    hook_dd(&ui.sr_dd);

    let st_s = state.clone();
    let u_s = ui.clone();
    ui.sync_offset_spin.connect_value_changed(move |_| {
        if !st_s.borrow().updating_ui {
            refresh_plan_preview(&st_s, &u_s);
        }
    });
}

fn sync_visibility_and_default_output(state: &Rc<RefCell<AppState>>, ui: &UiHandles) {
    let orig_mode = ui.orig_src_dd.selected();
    ui.embedded_track_row.set_visible(orig_mode == 0);
    ui.ext_orig_row.set_visible(orig_mode == 1);

    let audio_mode = ui.audio_mode_dd.selected();
    ui.short_tail_row.set_visible(audio_mode == 0);
    ui.mix_box.set_visible(audio_mode == 1);

    let sub_mode = ui.sub_mode_dd.selected();
    ui.sub_embed_row.set_visible(sub_mode != 0);

    // Update auto-generated save path extension when user hasn't typed a custom path.
    let fmt = selected_format(ui);
    let current_text = ui.save_path_entry.text().to_string();
    let user_custom = state.borrow().output_user_customized;
    if !user_custom {
        if let Some(ref vpath) = state.borrow().video_path {
            let suggested = suggest_output_path(vpath, fmt);
            ui.save_path_entry.set_text(&suggested.to_string_lossy());
            state.borrow_mut().output_path = Some(suggested);
        }
    } else if !current_text.is_empty() {
        let mut p = PathBuf::from(&current_text);
        p.set_extension(fmt.extension());
        ui.save_path_entry.set_text(&p.to_string_lossy());
        state.borrow_mut().output_path = Some(p);
    }
}

fn set_video_file(state: &Rc<RefCell<AppState>>, ui: &UiHandles, path: Option<PathBuf>) {
    let lang = state.borrow().lang;
    let s = strings(lang);
    let probe = path.as_deref().and_then(|p| {
        state
            .borrow()
            .engine
            .as_ref()
            .and_then(|e| e.inspect_media(p).ok())
    });

    {
        let mut st = state.borrow_mut();
        st.video_path = path.clone();
        st.video_probe = probe.clone();
    }

    if let Some(ref p) = path {
        ui.video_path_lbl.set_text(&p.to_string_lossy());
        ui.video_row.add_css_class("drop-row-ready");
        if let Some(ref pr) = probe {
            ui.video_meta_lbl.set_text(&format_video_probe(pr, lang));
            populate_embedded_audio_dropdown(state, ui, pr);
        } else {
            ui.video_meta_lbl.set_text(if lang == Language::Fa {
                "خطا در خواندن مشخصات ویدیو با FFprobe"
            } else {
                "Could not probe video with FFprobe"
            });
        }
        if !state.borrow().output_user_customized {
            let suggested = suggest_output_path(p, selected_format(ui));
            ui.save_path_entry.set_text(&suggested.to_string_lossy());
            state.borrow_mut().output_path = Some(suggested);
        }
    } else {
        ui.video_path_lbl.set_text(s.no_file_selected);
        ui.video_meta_lbl.set_text("");
        ui.video_row.remove_css_class("drop-row-ready");
    }

    refresh_plan_preview(state, ui);
}

fn set_dub_file(state: &Rc<RefCell<AppState>>, ui: &UiHandles, path: Option<PathBuf>) {
    let lang = state.borrow().lang;
    let s = strings(lang);
    let probe = path.as_deref().and_then(|p| {
        state
            .borrow()
            .engine
            .as_ref()
            .and_then(|e| e.inspect_media(p).ok())
    });

    {
        let mut st = state.borrow_mut();
        st.dub_path = path.clone();
        st.dub_probe = probe.clone();
    }

    if let Some(ref p) = path {
        ui.dub_path_lbl.set_text(&p.to_string_lossy());
        ui.dub_row.add_css_class("drop-row-ready");
        if let Some(ref pr) = probe {
            ui.dub_meta_lbl.set_text(&format_audio_probe(pr, lang));
        } else {
            ui.dub_meta_lbl.set_text(if lang == Language::Fa {
                "خطا در خواندن فایل صوتی دوبله با FFprobe"
            } else {
                "Could not probe dubbed audio with FFprobe"
            });
        }
    } else {
        ui.dub_path_lbl.set_text(s.no_file_selected);
        ui.dub_meta_lbl.set_text("");
        ui.dub_row.remove_css_class("drop-row-ready");
    }

    refresh_plan_preview(state, ui);
}

fn set_external_orig_file(state: &Rc<RefCell<AppState>>, ui: &UiHandles, path: Option<PathBuf>) {
    let lang = state.borrow().lang;
    let s = strings(lang);
    let probe = path.as_deref().and_then(|p| {
        state
            .borrow()
            .engine
            .as_ref()
            .and_then(|e| e.inspect_media(p).ok())
    });
    {
        let mut st = state.borrow_mut();
        st.external_orig_path = path.clone();
        st.external_orig_probe = probe;
    }
    if let Some(ref p) = path {
        ui.ext_orig_path_lbl.set_text(&p.to_string_lossy());
    } else {
        ui.ext_orig_path_lbl.set_text(s.no_file_selected);
    }
    refresh_plan_preview(state, ui);
}

fn set_subtitle_file(
    state: &Rc<RefCell<AppState>>,
    ui: &UiHandles,
    slot: SubtitleSlot,
    path: Option<PathBuf>,
) {
    let s = strings(state.borrow().lang);
    {
        let mut st = state.borrow_mut();
        match slot {
            SubtitleSlot::Original => st.sub_orig_path = path.clone(),
            SubtitleSlot::Translated => st.sub_trans_path = path.clone(),
            SubtitleSlot::Bilingual => st.sub_bi_path = path.clone(),
        }
    }
    let label = match slot {
        SubtitleSlot::Original => &ui.sub_orig_path_lbl,
        SubtitleSlot::Translated => &ui.sub_trans_path_lbl,
        SubtitleSlot::Bilingual => &ui.sub_bi_path_lbl,
    };
    if let Some(ref p) = path {
        label.set_text(&p.to_string_lossy());
    } else {
        label.set_text(s.no_file_selected);
    }
    refresh_plan_preview(state, ui);
}

fn populate_embedded_audio_dropdown(
    state: &Rc<RefCell<AppState>>,
    ui: &UiHandles,
    probe: &MediaProbe,
) {
    let lang = state.borrow().lang;
    let items: Vec<String> = if probe.audio_streams.is_empty() {
        vec![if lang == Language::Fa {
            "هیچ صدای داخلی یافت نشد".to_string()
        } else {
            "No embedded audio found".to_string()
        }]
    } else {
        probe
            .audio_streams
            .iter()
            .map(|a| {
                let l = a.language.as_deref().unwrap_or("und");
                format!(
                    "#{} ({}) • {} • {} Hz • {} ch",
                    a.audio_ordinal + 1,
                    l,
                    a.codec_name,
                    a.sample_rate,
                    a.channels
                )
            })
            .collect()
    };
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    state.borrow_mut().updating_ui = true;
    ui.embedded_track_dd
        .set_model(Some(&StringList::new(&refs)));
    ui.embedded_track_dd.set_selected(0);
    state.borrow_mut().updating_ui = false;
}

fn build_job_config(state: &AppState, ui: &UiHandles) -> Option<JobConfig> {
    let video_path = state.video_path.clone()?;
    let dub_path = state.dub_path.clone()?;
    let out_text = ui.save_path_entry.text().trim().to_string();
    let output_path = if out_text.is_empty() {
        suggest_output_path(&video_path, selected_format(ui))
    } else {
        PathBuf::from(out_text)
    };

    let mut cfg = JobConfig::new(video_path, dub_path, output_path);
    cfg.original_audio_source = match ui.orig_src_dd.selected() {
        0 => {
            let idx = ui.embedded_track_dd.selected() as usize;
            if let Some(ref vp) = state.video_probe {
                if idx < vp.audio_streams.len() {
                    OriginalAudioSource::EmbeddedIndex(idx)
                } else {
                    OriginalAudioSource::None
                }
            } else {
                OriginalAudioSource::AutoEmbedded
            }
        }
        1 => match &state.external_orig_path {
            Some(p) => OriginalAudioSource::External(p.clone()),
            None => OriginalAudioSource::None,
        },
        _ => OriginalAudioSource::None,
    };

    cfg.audio_mode = match ui.audio_mode_dd.selected() {
        1 => AudioMode::Mix,
        2 => AudioMode::SeparateTracks,
        _ => AudioMode::Replace,
    };
    cfg.short_dub_tail_policy = match ui.short_tail_dd.selected() {
        1 => ShortDubTailPolicy::OriginalAudio,
        _ => ShortDubTailPolicy::Silence,
    };
    cfg.sync_offset_ms = ui.sync_offset_spin.value().round() as i64;

    cfg.mix_settings.original_volume = (ui.orig_vol_spin.value() as f32) / 100.0;
    cfg.mix_settings.dub_volume = (ui.dub_vol_spin.value() as f32) / 100.0;
    cfg.mix_settings.fade_ms = ui.fade_ms_spin.value().round() as u32;
    cfg.mix_settings.prevent_clipping = ui.prevent_clipping_chk.is_active();
    cfg.mix_settings.loudnorm = ui.loudnorm_chk.is_active();

    cfg.subtitle_source_mode = match ui.sub_mode_dd.selected() {
        1 => SubtitleSourceMode::OriginalOnly,
        2 => SubtitleSourceMode::TranslatedOnly,
        3 => SubtitleSourceMode::Bilingual,
        _ => SubtitleSourceMode::None,
    };
    cfg.subtitle_embed_mode = match ui.sub_embed_dd.selected() {
        1 => SubtitleEmbedMode::Hardcoded,
        _ => SubtitleEmbedMode::Soft,
    };
    cfg.original_subtitle_path = state.sub_orig_path.clone();
    cfg.translated_subtitle_path = state.sub_trans_path.clone();
    cfg.bilingual_subtitle_path = state.sub_bi_path.clone();

    if let Some(font) = state.fonts.get(ui.sub_font_dd.selected() as usize) {
        cfg.subtitle_style.font_name = font.clone();
    }
    cfg.subtitle_style.font_size = ui.sub_size_spin.value().round() as u32;
    cfg.subtitle_style.primary_color = rgba_to_hex(&ui.sub_pcolor_btn.rgba());
    cfg.subtitle_style.secondary_color = rgba_to_hex(&ui.sub_scolor_btn.rgba());
    cfg.subtitle_style.back_color = rgba_to_hex(&ui.sub_bcolor_btn.rgba());
    cfg.subtitle_style.background = match ui.sub_bg_dd.selected() {
        1 => SubtitleBackground::OpaqueBox,
        2 => SubtitleBackground::OutlineOnly,
        _ => SubtitleBackground::TranslucentBox,
    };
    cfg.subtitle_style.position = match ui.sub_pos_dd.selected() {
        1 => SubtitlePosition::Middle,
        2 => SubtitlePosition::Top,
        _ => SubtitlePosition::Bottom,
    };
    cfg.subtitle_style.bilingual_order = match ui.sub_order_dd.selected() {
        1 => BilingualOrder::OriginalTopTranslatedBottom,
        _ => BilingualOrder::TranslatedTopOriginalBottom,
    };
    cfg.subtitle_style.force_rtl = ui.sub_rtl_chk.is_active();
    cfg.subtitle_style.bold = ui.sub_bold_chk.is_active();

    cfg.output.format = selected_format(ui);
    cfg.output.quality_preset = match ui.quality_dd.selected() {
        1 => QualityPreset::High,
        2 => QualityPreset::Balanced,
        3 => QualityPreset::Compact,
        _ => QualityPreset::PreserveOriginal,
    };
    cfg.output.video_codec = match ui.vcodec_dd.selected() {
        1 => VideoCodec::H264,
        2 => VideoCodec::H265,
        3 => VideoCodec::Vp9,
        4 => VideoCodec::Av1,
        _ => VideoCodec::AutoOrCopy,
    };
    cfg.output.resolution = match ui.res_dd.selected() {
        1 => TargetResolution::P2160,
        2 => TargetResolution::P1080,
        3 => TargetResolution::P720,
        4 => TargetResolution::P480,
        _ => TargetResolution::Original,
    };
    let vb = ui.vbitrate_spin.value().round() as u32;
    cfg.output.video_bitrate_kbps = if vb > 0 { Some(vb) } else { None };
    cfg.output.audio_codec = match ui.acodec_dd.selected() {
        1 => AudioCodec::Aac,
        2 => AudioCodec::Opus,
        3 => AudioCodec::Mp3,
        4 => AudioCodec::Flac,
        _ => AudioCodec::Auto,
    };
    let ab = ui.abitrate_spin.value().round() as u32;
    cfg.output.audio_bitrate_kbps = if ab > 0 { Some(ab) } else { None };
    cfg.output.sample_rate_hz = match ui.sr_dd.selected() {
        1 => Some(48_000),
        2 => Some(44_100),
        _ => None,
    };

    Some(cfg)
}

fn refresh_plan_preview(state: &Rc<RefCell<AppState>>, ui: &UiHandles) {
    let st = state.borrow();
    let lang = st.lang;
    let Some(cfg) = build_job_config(&st, ui) else {
        ui.plan_banner_lbl.set_visible(false);
        ui.mode_banner_lbl.set_visible(false);
        ui.advisory_banner_lbl.set_visible(false);
        return;
    };
    let Some(ref engine) = st.engine else {
        ui.plan_banner_lbl.set_visible(false);
        return;
    };

    match engine.plan(&cfg) {
        Ok(plan) => {
            let t = &plan.summary.timeline;
            let diff_s = (t.dub_vs_video_delta_ms.abs() as f64) / 1000.0;
            let plan_text = match lang {
                Language::Fa => {
                    if t.black_tail_ms > 0 {
                        format!(
                            "مدت ویدیو: {} | پایان دوبله: {} ({:.2} ثانیه طولانی‌تر) ← صفحه سیاه انتهایی خودکار: {:.2} ثانیه | مدت نهایی خروجی: {}",
                            format_duration_ms(t.video_duration_ms),
                            format_duration_ms(t.dub_end_ms),
                            diff_s,
                            (t.black_tail_ms as f64) / 1000.0,
                            format_duration_ms(t.final_duration_ms),
                        )
                    } else if t.dub_vs_video_delta_ms < 0 {
                        format!(
                            "مدت ویدیو: {} | پایان دوبله: {} ({:.2} ثانیه کوتاه‌تر) ← مدت نهایی خروجی: {}",
                            format_duration_ms(t.video_duration_ms),
                            format_duration_ms(t.dub_end_ms),
                            diff_s,
                            format_duration_ms(t.final_duration_ms),
                        )
                    } else {
                        format!(
                            "مدت ویدیو و دوبله برابر است: {}",
                            format_duration_ms(t.final_duration_ms)
                        )
                    }
                }
                Language::En => {
                    if t.black_tail_ms > 0 {
                        format!(
                            "Video: {} | Dub end: {} (+{:.2}s longer) -> Automatic black tail: {:.2}s | Final duration: {}",
                            format_duration_ms(t.video_duration_ms),
                            format_duration_ms(t.dub_end_ms),
                            diff_s,
                            (t.black_tail_ms as f64) / 1000.0,
                            format_duration_ms(t.final_duration_ms),
                        )
                    } else if t.dub_vs_video_delta_ms < 0 {
                        format!(
                            "Video: {} | Dub end: {} (-{:.2}s shorter) -> Final duration: {}",
                            format_duration_ms(t.video_duration_ms),
                            format_duration_ms(t.dub_end_ms),
                            diff_s,
                            format_duration_ms(t.final_duration_ms),
                        )
                    } else {
                        format!(
                            "Video and dub durations match: {}",
                            format_duration_ms(t.final_duration_ms)
                        )
                    }
                }
            };
            ui.plan_banner_lbl.set_text(&plan_text);
            ui.plan_banner_lbl.set_visible(true);

            let mode_text = match &plan.summary.video_mode {
                VideoProcessingMode::StreamCopy { codec } => match lang {
                    Language::Fa => {
                        format!("حالت تصویر: Stream Copy ({codec}) — بدون افت کیفیت و بسیار سریع")
                    }
                    Language::En => format!("Video Mode: Stream Copy ({codec}) — lossless & fast"),
                },
                VideoProcessingMode::Reencode {
                    reasons,
                    target_codec,
                    target_width,
                    target_height,
                } => {
                    let r_list: Vec<&str> = reasons.iter().map(|r| r.label(lang)).collect();
                    match lang {
                        Language::Fa => format!(
                            "حالت تصویر: رمزگذاری مجدد باکیفیت ({target_codec}، {target_width}×{target_height}) — علت: {}",
                            r_list.join("، ")
                        ),
                        Language::En => format!(
                            "Video Mode: High-quality re-encode ({target_codec}, {target_width}x{target_height}) — Reason: {}",
                            r_list.join(", ")
                        ),
                    }
                }
            };
            ui.mode_banner_lbl.set_text(&mode_text);
            ui.mode_banner_lbl.set_visible(true);

            if plan.summary.advisories.is_empty() {
                ui.advisory_banner_lbl.set_visible(false);
            } else {
                let msgs: Vec<&str> = plan
                    .summary
                    .advisories
                    .iter()
                    .map(|a| match lang {
                        Language::Fa => a.message_fa.as_str(),
                        Language::En => a.message_en.as_str(),
                    })
                    .collect();
                ui.advisory_banner_lbl.set_text(&msgs.join("\n"));
                ui.advisory_banner_lbl.set_visible(true);
            }
        }
        Err(err) => {
            ui.plan_banner_lbl.set_visible(false);
            ui.mode_banner_lbl.set_visible(false);
            ui.advisory_banner_lbl
                .set_text(&err.localized_message(lang));
            ui.advisory_banner_lbl.set_visible(true);
        }
    }
}

fn start_processing(state: &Rc<RefCell<AppState>>, ui: &UiHandles) {
    let (cfg, overrides, lang) = {
        let st = state.borrow();
        if st.is_running {
            return;
        }
        let Some(cfg) = build_job_config(&st, ui) else {
            let msg = if st.lang == Language::Fa {
                "لطفاً ابتدا فایل ویدیوی اصلی و فایل صدای دوبله را انتخاب کنید."
            } else {
                "Please select both a main video file and a dubbed audio file first."
            };
            ui.result_banner_lbl.set_css_classes(&["badge-error"]);
            ui.result_banner_lbl.set_text(msg);
            ui.result_banner_lbl.set_visible(true);
            return;
        };
        (cfg, st.tool_overrides.clone(), st.lang)
    };

    let cancel_token = CancelToken::new();
    {
        let mut st = state.borrow_mut();
        st.is_running = true;
        st.stage = ProcessingStage::InspectingInputs;
        st.cancel_token = Some(cancel_token.clone());
    }

    ui.start_btn.set_sensitive(false);
    ui.cancel_btn.set_sensitive(true);
    ui.open_folder_btn.set_visible(false);
    ui.result_banner_lbl.set_visible(false);
    ui.progress_bar.set_fraction(0.02);
    ui.stage_badge_lbl
        .set_text(ProcessingStage::InspectingInputs.label(lang));

    let (tx, rx) = async_channel::unbounded::<WorkerEvent>();
    let cancel_bg = cancel_token.clone();
    thread::spawn(move || {
        let res = match OpenDubEngine::discover(&overrides) {
            Ok(engine) => engine.run(&cfg, &cancel_bg, |prog| {
                let _ = tx.send_blocking(WorkerEvent::Progress(prog));
            }),
            Err(err) => Err(err),
        };
        let _ = tx.send_blocking(WorkerEvent::Finished(res));
    });

    let state_ui = state.clone();
    let ui_c = ui.clone();
    glib::MainContext::default().spawn_local(async move {
        while let Ok(ev) = rx.recv().await {
            let cur_lang = state_ui.borrow().lang;
            let s = strings(cur_lang);
            match ev {
                WorkerEvent::Progress(p) => {
                    state_ui.borrow_mut().stage = p.stage;
                    ui_c.progress_bar
                        .set_fraction((p.percentage / 100.0).clamp(0.0, 1.0));
                    ui_c.progress_bar
                        .set_text(Some(&format!("{:.1}%", p.percentage)));
                    ui_c.stage_badge_lbl.set_text(p.stage.label(cur_lang));

                    let eta_str = p
                        .eta_ms
                        .map(format_duration_ms)
                        .unwrap_or_else(|| "—".to_string());
                    let spd_str = p
                        .speed_x
                        .map(|v| format!("{v:.2}x"))
                        .unwrap_or_else(|| "—".to_string());
                    ui_c.metrics_lbl.set_text(&format!(
                        "{}: {}   |   {}: {}   |   {}: {}   |   {}: {}",
                        s.elapsed_label,
                        format_duration_ms(p.elapsed_ms),
                        s.eta_label,
                        eta_str,
                        s.speed_label,
                        spd_str,
                        s.size_label,
                        format_bytes(p.output_bytes),
                    ));
                }
                WorkerEvent::Finished(res) => {
                    {
                        let mut st = state_ui.borrow_mut();
                        st.is_running = false;
                        st.cancel_token = None;
                    }
                    ui_c.start_btn.set_sensitive(true);
                    ui_c.cancel_btn.set_sensitive(false);

                    match res {
                        Ok(report) => {
                            state_ui.borrow_mut().stage = ProcessingStage::Completed;
                            state_ui.borrow_mut().last_completed_output =
                                Some(report.output_path.clone());
                            ui_c.progress_bar.set_fraction(1.0);
                            ui_c.progress_bar.set_text(Some("100%"));
                            ui_c.stage_badge_lbl
                                .set_text(ProcessingStage::Completed.label(cur_lang));
                            ui_c.open_folder_btn.set_visible(true);
                            ui_c.result_banner_lbl.set_css_classes(&["badge-ok"]);
                            let msg = match cur_lang {
                                Language::Fa => format!(
                                    "خروجی با موفقیت ساخته شد: {} ({}) | مدت نهایی: {}",
                                    report.output_path.display(),
                                    format_bytes(report.output_bytes),
                                    format_duration_ms(
                                        report
                                            .actual_duration_ms
                                            .unwrap_or(report.expected_duration_ms)
                                    ),
                                ),
                                Language::En => format!(
                                    "Completed successfully: {} ({}) | Duration: {}",
                                    report.output_path.display(),
                                    format_bytes(report.output_bytes),
                                    format_duration_ms(
                                        report
                                            .actual_duration_ms
                                            .unwrap_or(report.expected_duration_ms)
                                    ),
                                ),
                            };
                            ui_c.result_banner_lbl.set_text(&msg);
                            ui_c.result_banner_lbl.set_visible(true);
                        }
                        Err(err) => {
                            let new_stage = if matches!(err, EngineError::Cancelled) {
                                ProcessingStage::Cancelled
                            } else {
                                ProcessingStage::Failed
                            };
                            state_ui.borrow_mut().stage = new_stage;
                            ui_c.stage_badge_lbl.set_text(new_stage.label(cur_lang));
                            ui_c.result_banner_lbl.set_css_classes(&[
                                if new_stage == ProcessingStage::Cancelled {
                                    "badge-warn"
                                } else {
                                    "badge-error"
                                },
                            ]);
                            ui_c.result_banner_lbl
                                .set_text(&err.localized_message(cur_lang));
                            ui_c.result_banner_lbl.set_visible(true);
                        }
                    }
                    break;
                }
            }
        }
    });
}

fn refresh_translations(
    state: &Rc<RefCell<AppState>>,
    ui: &UiHandles,
    main_page: &gtk4::StackPage,
    adv_page: &gtk4::StackPage,
) {
    let (lang, dark, stage, v_probe, d_probe, has_v, has_d, has_ext, has_so, has_st, has_sb) = {
        let mut st = state.borrow_mut();
        st.updating_ui = true;
        (
            st.lang,
            st.dark_theme,
            st.stage,
            st.video_probe.clone(),
            st.dub_probe.clone(),
            st.video_path.is_some(),
            st.dub_path.is_some(),
            st.external_orig_path.is_some(),
            st.sub_orig_path.is_some(),
            st.sub_trans_path.is_some(),
            st.sub_bi_path.is_some(),
        )
    };
    let s = strings(lang);
    let dir = match lang {
        Language::Fa => TextDirection::Rtl,
        Language::En => TextDirection::Ltr,
    };
    Widget::set_default_direction(dir);
    ui.window.set_direction(dir);
    ui.root_box.set_direction(dir);
    ui.stack.set_direction(dir);

    ui.window.set_title(Some(s.app_title));
    main_page.set_title(s.tab_main);
    adv_page.set_title(s.tab_advanced);
    ui.lang_btn.set_label(s.lang_toggle);
    ui.theme_btn
        .set_label(if dark { s.theme_light } else { s.theme_dark });

    ui.sec_inputs_lbl.set_text(s.section_inputs);
    ui.hint_dnd_lbl.set_text(s.hint_drag_drop);
    ui.video_title_lbl.set_text(s.video_label);
    ui.video_pick_btn.set_label(s.pick_file);
    ui.video_clear_btn.set_label(s.clear_file);
    if let Some(ref pr) = v_probe {
        ui.video_meta_lbl.set_text(&format_video_probe(pr, lang));
    } else if !has_v {
        ui.video_path_lbl.set_text(s.no_file_selected);
    }

    ui.dub_title_lbl.set_text(s.dub_label);
    ui.dub_pick_btn.set_label(s.pick_file);
    ui.dub_clear_btn.set_label(s.clear_file);
    if let Some(ref pr) = d_probe {
        ui.dub_meta_lbl.set_text(&format_audio_probe(pr, lang));
    } else if !has_d {
        ui.dub_path_lbl.set_text(s.no_file_selected);
    }

    ui.opt_expander.set_label(Some(s.optional_inputs_expander));
    ui.orig_src_lbl.set_text(s.orig_audio_mode_label);
    set_dropdown_items(&ui.orig_src_dd, &s.orig_audio_embedded_items);
    ui.embedded_track_lbl.set_text(s.embedded_track_label);
    ui.ext_orig_lbl.set_text(s.external_orig_audio_label);
    ui.ext_orig_pick_btn.set_label(s.pick_file);
    if !has_ext {
        ui.ext_orig_path_lbl.set_text(s.no_file_selected);
    }

    ui.sub_orig_lbl.set_text(s.sub_orig_label);
    ui.sub_orig_pick_btn.set_label(s.pick_file);
    ui.sub_orig_clear_btn.set_label(s.clear_file);
    if !has_so {
        ui.sub_orig_path_lbl.set_text(s.no_file_selected);
    }

    ui.sub_trans_lbl.set_text(s.sub_trans_label);
    ui.sub_trans_pick_btn.set_label(s.pick_file);
    ui.sub_trans_clear_btn.set_label(s.clear_file);
    if !has_st {
        ui.sub_trans_path_lbl.set_text(s.no_file_selected);
    }

    ui.sub_bi_lbl.set_text(s.sub_bilingual_label);
    ui.sub_bi_pick_btn.set_label(s.pick_file);
    ui.sub_bi_clear_btn.set_label(s.clear_file);
    if !has_sb {
        ui.sub_bi_path_lbl.set_text(s.no_file_selected);
    }

    ui.sec_sync_lbl.set_text(s.section_sync_audio);
    ui.sync_offset_lbl.set_text(s.sync_offset_label);
    ui.audio_mode_lbl.set_text(s.audio_mode_label);
    set_dropdown_items(&ui.audio_mode_dd, &s.audio_modes);
    ui.short_tail_lbl.set_text(s.short_tail_label);
    set_dropdown_items(&ui.short_tail_dd, &s.short_tail_items);

    ui.orig_vol_lbl.set_text(s.orig_vol_label);
    ui.dub_vol_lbl.set_text(s.dub_vol_label);
    ui.fade_ms_lbl.set_text(s.fade_ms_label);
    ui.prevent_clipping_chk
        .set_label(Some(s.prevent_clipping_label));
    ui.loudnorm_chk.set_label(Some(s.loudnorm_label));

    ui.sec_sub_out_lbl.set_text(s.section_sub_output);
    ui.sub_mode_lbl.set_text(s.sub_mode_label);
    set_dropdown_items(&ui.sub_mode_dd, &s.sub_modes);
    ui.sub_embed_lbl.set_text(s.sub_embed_label);
    set_dropdown_items(&ui.sub_embed_dd, &s.sub_embeds);
    ui.format_lbl.set_text(s.format_label);
    ui.quality_lbl.set_text(s.quality_label);
    set_dropdown_items(&ui.quality_dd, &s.quality_items);
    ui.save_path_lbl.set_text(s.save_path_label);
    ui.save_pick_btn.set_label(s.choose_save_path);

    ui.sec_progress_lbl.set_text(s.section_progress);
    ui.start_btn.set_label(s.start_btn);
    ui.cancel_btn.set_label(s.cancel_btn);
    ui.open_folder_btn.set_label(s.open_folder_btn);
    ui.stage_badge_lbl.set_text(stage.label(lang));

    ui.adv_enc_title_lbl.set_text(s.adv_encoding_title);
    ui.vcodec_lbl.set_text(s.video_codec_label);
    set_dropdown_items(&ui.vcodec_dd, &s.video_codecs);
    ui.res_lbl.set_text(s.resolution_label);
    set_dropdown_items(&ui.res_dd, &s.resolutions);
    ui.vbitrate_lbl.set_text(s.video_bitrate_label);
    ui.acodec_lbl.set_text(s.audio_codec_label);
    set_dropdown_items(&ui.acodec_dd, &s.audio_codecs);
    ui.abitrate_lbl.set_text(s.audio_bitrate_label);
    ui.sr_lbl.set_text(s.sample_rate_label);
    set_dropdown_items(&ui.sr_dd, &s.sample_rates);

    ui.adv_sub_title_lbl.set_text(s.adv_subtitle_title);
    ui.sub_font_lbl.set_text(s.sub_font_label);
    ui.sub_size_lbl.set_text(s.sub_size_label);
    ui.sub_pcolor_lbl.set_text(s.sub_primary_color_label);
    ui.sub_scolor_lbl.set_text(s.sub_secondary_color_label);
    ui.sub_bcolor_lbl.set_text(s.sub_back_color_label);
    ui.sub_bg_lbl.set_text(s.sub_bg_label);
    set_dropdown_items(&ui.sub_bg_dd, &s.sub_bgs);
    ui.sub_pos_lbl.set_text(s.sub_pos_label);
    set_dropdown_items(&ui.sub_pos_dd, &s.sub_positions);
    ui.sub_order_lbl.set_text(s.sub_order_label);
    set_dropdown_items(&ui.sub_order_dd, &s.sub_orders);
    ui.sub_rtl_chk.set_label(Some(s.sub_force_rtl_label));
    ui.sub_bold_chk.set_label(Some(s.sub_bold_label));

    ui.adv_tools_title_lbl.set_text(s.adv_tools_title);
    ui.ffmpeg_lbl.set_text(s.ffmpeg_path_label);
    ui.ffmpeg_entry
        .set_placeholder_text(Some(s.auto_detect_placeholder));
    ui.ffprobe_lbl.set_text(s.ffprobe_path_label);
    ui.ffprobe_entry
        .set_placeholder_text(Some(s.auto_detect_placeholder));
    ui.apply_tools_btn.set_label(s.apply_tools_btn);

    state.borrow_mut().updating_ui = false;
    update_tools_status_label(state, ui);
}

fn update_tools_status_label(state: &Rc<RefCell<AppState>>, ui: &UiHandles) {
    let st = state.borrow();
    if let Some(ref eng) = st.engine {
        let caps = &eng.tools.capabilities;
        let text = match st.lang {
            Language::Fa => format!(
                "ابزار فعال: {} | کدک‌ها: x264={}, x265={}, VP9={}, AV1={}, AAC={}, Opus={}, libass={}",
                eng.tools.ffmpeg_version,
                caps.has_libx264,
                caps.has_libx265,
                caps.has_libvpx_vp9,
                caps.has_libsvtav1,
                caps.has_aac,
                caps.has_libopus,
                caps.has_libass
            ),
            Language::En => format!(
                "Active: {} | Codecs: x264={}, x265={}, VP9={}, AV1={}, AAC={}, Opus={}, libass={}",
                eng.tools.ffmpeg_version,
                caps.has_libx264,
                caps.has_libx265,
                caps.has_libvpx_vp9,
                caps.has_libsvtav1,
                caps.has_aac,
                caps.has_libopus,
                caps.has_libass
            ),
        };
        ui.tools_status_lbl.set_text(&text);
    } else if let Some(ref err) = st.tool_error {
        ui.tools_status_lbl.set_text(err);
    }
}

fn set_dropdown_items(dd: &DropDown, items: &[&str]) {
    let prev = dd.selected();
    dd.set_model(Some(&StringList::new(items)));
    if (prev as usize) < items.len() {
        dd.set_selected(prev);
    }
}

fn selected_format(ui: &UiHandles) -> OutputFormat {
    match ui.format_dd.selected() {
        1 => OutputFormat::Mkv,
        2 => OutputFormat::Webm,
        _ => OutputFormat::Mp4,
    }
}

fn suggest_output_path(video_path: &Path, fmt: OutputFormat) -> PathBuf {
    let parent = video_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = video_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    parent.join(format!("{stem}_dubbed.{}", fmt.extension()))
}

fn format_video_probe(probe: &MediaProbe, lang: Language) -> String {
    let Some(v) = probe.primary_video() else {
        return String::new();
    };
    let dur = format_duration_ms(probe.video_duration_ms());
    let fps = v.effective_fps.as_f64();
    let audio_cnt = probe.audio_streams.len();
    match lang {
        Language::Fa => format!(
            "مدت: {dur} • رزولوشن: {}×{} • نرخ فریم: {fps:.2} fps • کدک: {} • ترک صوتی داخلی: {audio_cnt}",
            v.width, v.height, v.codec_name
        ),
        Language::En => format!(
            "Duration: {dur} • Resolution: {}x{} • FPS: {fps:.2} • Codec: {} • Embedded audio tracks: {audio_cnt}",
            v.width, v.height, v.codec_name
        ),
    }
}

fn format_audio_probe(probe: &MediaProbe, lang: Language) -> String {
    let Some(a) = probe.primary_audio() else {
        return String::new();
    };
    let dur = format_duration_ms(probe.audio_duration_ms(0));
    match lang {
        Language::Fa => format!(
            "مدت: {dur} • کدک: {} • نرخ نمونه: {} Hz • کانال: {}",
            a.codec_name, a.sample_rate, a.channels
        ),
        Language::En => format!(
            "Duration: {dur} • Codec: {} • Sample rate: {} Hz • Channels: {}",
            a.codec_name, a.sample_rate, a.channels
        ),
    }
}

fn make_card() -> GtkBox {
    let b = GtkBox::new(Orientation::Vertical, 10);
    b.add_css_class("studio-card");
    b
}

fn make_section_label() -> Label {
    Label::builder()
        .xalign(0.0)
        .css_classes(["section-title"])
        .build()
}

fn make_file_drop_row() -> (GtkBox, Label, Label, Button, Button) {
    let outer = GtkBox::new(Orientation::Vertical, 6);
    outer.add_css_class("drop-row");

    let top = GtkBox::new(Orientation::Horizontal, 8);
    let path_lbl = Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk4::pango::EllipsizeMode::Middle)
        .build();
    let pick_btn = Button::new();
    let clear_btn = Button::new();
    top.append(&path_lbl);
    top.append(&pick_btn);
    top.append(&clear_btn);

    let meta_lbl = Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["muted-meta"])
        .build();

    outer.append(&top);
    outer.append(&meta_lbl);
    (outer, path_lbl, meta_lbl, pick_btn, clear_btn)
}

fn make_compact_picker_row() -> (GtkBox, Label, Label, Button, Button) {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::builder().xalign(0.0).width_chars(28).build();
    let path_lbl = Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk4::pango::EllipsizeMode::Middle)
        .css_classes(["muted-meta"])
        .build();
    let pick_btn = Button::new();
    let clear_btn = Button::new();
    row.append(&title);
    row.append(&path_lbl);
    row.append(&pick_btn);
    row.append(&clear_btn);
    (row, title, path_lbl, pick_btn, clear_btn)
}

fn make_labeled_row<W: IsA<Widget>>(label: &Label, widget: &W) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 12);
    label.set_width_chars(28);
    row.append(label);
    widget.set_hexpand(true);
    row.append(widget);
    row
}
