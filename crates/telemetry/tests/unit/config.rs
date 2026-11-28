use bakalibrary_telemetry::config::TelemetryConfig;

#[test]
fn default_filter_is_info() {
    assert_eq!(TelemetryConfig::default().log_directive(), "info");
}

#[test]
fn blank_filter_reads_as_info() {
    let config = TelemetryConfig {
        log_filter: "   ".to_owned(),
    };
    assert_eq!(config.log_directive(), "info");
}

#[test]
fn filter_is_trimmed_and_kept() {
    let config = TelemetryConfig {
        log_filter: " info,bakalibrary=debug ".to_owned(),
    };
    assert_eq!(config.log_directive(), "info,bakalibrary=debug");
}
