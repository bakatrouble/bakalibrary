use bakalibrary_telemetry::init::parse_log_filter;

#[test]
fn documented_filters_parse() {
    for directive in [
        "info",
        "debug",
        "info,bakalibrary=debug",
        "warn,bakalibrary_engine=trace",
    ] {
        let filter = parse_log_filter(directive);
        assert!(!filter.to_string().is_empty(), "{directive}");
    }
    // A single level round-trips; directives may be reordered by EnvFilter.
    assert_eq!(parse_log_filter("info").to_string(), "info");
    assert!(
        parse_log_filter("info,bakalibrary=debug")
            .to_string()
            .contains("bakalibrary=debug")
    );
}

#[test]
fn garbage_falls_back_to_info() {
    assert_eq!(parse_log_filter("[[[not a filter").to_string(), "info");
    assert_eq!(parse_log_filter("").to_string(), "info");
}
