pub mod audio_cpal;
pub mod settings;
pub mod ui;
pub mod visualizer;

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn android_main(app: android_activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    let data_dir = app.internal_data_path().map(|p| p.to_path_buf());
    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |builder| {
            builder.with_android_app(app);
        })),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "MIC DESTRUCTION X",
        options,
        Box::new(move |cc| Ok(Box::new(ui::MdxApp::new(cc, data_dir)))),
    );
}
