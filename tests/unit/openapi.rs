//! The committed OpenAPI document carries the routes and the SSE response.

#[test]
fn the_document_lists_every_route_group() {
    let document = bakalibrary::openapi::document();
    for path in [
        "/api/releases:",
        "/api/releases/{id}",
        "/api/releases/{id}/match",
        "/api/releases/{id}/overrides",
        "/api/releases/{id}/rescan",
        "/api/review:",
        "/api/search/{provider}",
        "/api/plan:",
        "/api/apply:",
        "/api/library:",
        "/api/problems:",
        "/api/stats:",
        "/api/events:",
        "/api/activity:",
        "/api/config:",
        "/api/images:",
        "/api/cleanup:",
        "/api/cleanup/trash",
        "/api/trash:",
        "/api/trash/{id}",
        "/api/trash/{id}/restore",
    ] {
        assert!(document.contains(path), "missing {path}");
    }
    assert!(document.contains("text/event-stream"));
    assert!(document.contains("ReleaseSummary"));
    assert!(document.contains("OverrideRequest"));
    assert!(document.contains("CleanupView"));
    assert!(document.contains("TrashItemView"));
    assert!(document.contains("application/problem+json"));
}

#[test]
fn the_document_has_one_of_the_supported_versions() {
    let document = bakalibrary::openapi::document();
    assert!(
        document.starts_with("openapi: \"3.1.0\""),
        "{:?}",
        &document[..40.min(document.len())]
    );
}
