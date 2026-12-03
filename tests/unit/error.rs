use vegetation_condition::PluginError;

#[test]
fn from_module4_maps_file_not_found() {
    let m4 = rgb_vegetation::AnalysisError::FileNotFound("missing.jpg".into());
    assert_eq!(
        PluginError::from_module4(m4),
        PluginError::FileNotFound("missing.jpg".into())
    );
}

#[test]
fn from_module4_maps_unsupported_format_to_value() {
    let m4 = rgb_vegetation::AnalysisError::UnsupportedFormat("bad format".into());
    assert_eq!(
        PluginError::from_module4(m4),
        PluginError::Value("bad format".into())
    );
}
