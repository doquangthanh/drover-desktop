use serde_json::{Map, json};

use super::*;

fn ms(base: Instant, n: u64) -> Instant { base + Duration::from_millis(n) }

#[test]
fn hover_card_waits_for_the_delay() {
    let t0 = Instant::now();
    let mut h = Hover::default();
    h.enter("t1", t0);
    assert_eq!(h.visible(ms(t0, 399)), None);
    assert_eq!(h.visible(ms(t0, 400)), Some("t1"));
}

#[test]
fn hover_card_is_instant_between_neighbours() {
    let t0 = Instant::now();
    let mut h = Hover::default();
    h.enter("t1", t0);
    // The card of t1 is up at 500 ms; the pointer moves to t2 at once (leave, then enter).
    h.leave("t1", ms(t0, 500));
    h.enter("t2", ms(t0, 510));
    assert_eq!(h.visible(ms(t0, 510)), Some("t2"));
}

#[test]
fn hover_card_delay_is_back_after_a_pause_or_when_no_card_was_up() {
    let t0 = Instant::now();
    let mut h = Hover::default();
    h.enter("t1", t0);
    h.leave("t1", ms(t0, 100)); // card never showed
    h.enter("t2", ms(t0, 110));
    assert_eq!(h.visible(ms(t0, 120)), None);
    h.leave("t2", ms(t0, 600)); // t2's card was up
    h.enter("t3", ms(t0, 600 + 300)); // pointer stayed away 300 ms
    assert_eq!(h.visible(ms(t0, 900)), None);
}

#[test]
fn hover_card_ignores_a_late_leave_of_the_old_chip() {
    let t0 = Instant::now();
    let mut h = Hover::default();
    h.enter("t1", t0);
    h.enter("t2", ms(t0, 10));
    h.leave("t1", ms(t0, 11));
    assert_eq!(h.visible(ms(t0, 500)), Some("t2"));
    h.leave("t2", ms(t0, 501));
    assert_eq!(h.visible(ms(t0, 502)), None);
}

#[test]
fn hover_card_text_for_docs_and_terminals() {
    let props: Map<String, serde_json::Value> = json!({"path": "src/a.rs"}).as_object().cloned().unwrap();
    let doc = doc_info("d1", &Item { kind: "file".into(), title: "a.rs".into(), props });
    assert_eq!((doc.title.as_str(), doc.kind.as_str(), doc.program.as_str()), ("a.rs", "file", "src/a.rs"));
    let url: Map<String, serde_json::Value> = json!({"url": "http://x"}).as_object().cloned().unwrap();
    assert_eq!(doc_info("d2", &Item { kind: "browser".into(), title: String::new(), props: url }).program, "http://x");
    assert_eq!(doc_info("d2", &Item { kind: "browser".into(), title: String::new(), props: Map::new() }).title, "d2");

    assert_eq!(terminal_info("work", "claude", "claude --x", "working", None).program, "claude");
    assert_eq!(terminal_info("sh", "shell", "zsh", "idle", None).program, "zsh");
    assert_eq!(terminal_info("sh", "", "", "", None).kind, "shell");
}
