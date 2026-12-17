mod app;
mod dialogs;
mod i18n;

use gtk4::prelude::*;
use gtk4::{Application, gio, glib};

use crate::app::build_ui;

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id("io.github.opendub_studio.OpenDubVideoStudio")
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    app.connect_activate(|app| {
        build_ui(app, None);
    });

    app.connect_open(|app, files, _hint| {
        let first_video = files.first().and_then(|f| f.path());
        build_ui(app, first_video);
    });

    app.run()
}
