use super::*;

#[test]
fn bare_host_port_gets_http() {
    assert_eq!(normalize_url("localhost:3000").as_deref(), Some("http://localhost:3000"));
    assert_eq!(normalize_url("  127.0.0.1:8080/a?b=1 ").as_deref(), Some("http://127.0.0.1:8080/a?b=1"));
    assert_eq!(normalize_url("localhost").as_deref(), Some("http://localhost"));
}

#[test]
fn http_and_https_are_kept() {
    assert_eq!(normalize_url("HTTPS://example.com/x#y").as_deref(), Some("https://example.com/x#y"));
    assert_eq!(normalize_url("http://localhost:3000/").as_deref(), Some("http://localhost:3000/"));
}

#[test]
fn other_schemes_empty_and_spaces_are_rejected() {
    for bad in ["javascript:alert(1)", "javascript://%0aalert(1)", "file:///etc/passwd", "data:text/html,<b>x</b>", "mailto:a@b.c",
        "ftp://example.com", "", "   ", "http://exa mple.com", "localhost: 3000", "http://", "http://:3000", "http://a b/c"] {
        assert_eq!(normalize_url(bad), None, "{bad}");
    }
}

#[test]
fn quick_open_only_takes_clear_addresses() {
    assert_eq!(url_from_query("localhost:3000").as_deref(), Some("http://localhost:3000"));
    assert_eq!(url_from_query("https://example.com").as_deref(), Some("https://example.com"));
    assert_eq!(url_from_query("www.example.com").as_deref(), Some("http://www.example.com"));
    assert_eq!(url_from_query("main.rs"), None);
    assert_eq!(url_from_query("src/main.rs"), None);
    assert_eq!(url_from_query("javascript:alert(1)"), None);
    assert_eq!(url_from_query(""), None);
}

#[test]
fn open_params_use_the_host_as_title() {
    let p = open_params("s1", "http://localhost:3000/a");
    assert_eq!(p["kind"], "browser");
    assert_eq!(p["props"]["url"], "http://localhost:3000/a");
    assert_eq!(p["title"], "localhost:3000");
}
