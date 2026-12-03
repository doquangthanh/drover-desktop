use super::*;

fn agent(tab: &str, name: &str) -> Agent {
    Agent { tab: tab.into(), name: name.into(), kind: "claude".into(), detail: "~/proj".into() }
}

#[test]
fn quick_open_orders_agents_then_new_terminal_then_files() {
    let files = vec!["src/b.rs".to_string(), "a.rs".to_string()];
    let r = rows(&[agent("t1", "fix bug"), agent("t2", "docs")], &files, "");
    let items: Vec<&Item> = r.iter().map(|x| &x.0).collect();
    assert_eq!(items, vec![&Item::Agent("t1".into()), &Item::Agent("t2".into()), &Item::NewTerminal, &Item::File("src/b.rs".into()), &Item::File("a.rs".into())]);
}

#[test]
fn quick_open_filters_agents_but_keeps_the_daemon_file_order() {
    let files = vec!["x/zeta.rs".to_string(), "alpha.rs".to_string()];
    let r = rows(&[agent("t1", "fix bug"), agent("t2", "docs")], &files, "DOC");
    assert_eq!(r[0].0, Item::Agent("t2".into()));
    assert!(!r.iter().any(|x| x.0 == Item::NewTerminal));
    // Files are already ranked by the daemon (fuzzy): not filtered again.
    assert_eq!(r[1].0, Item::File("x/zeta.rs".into()));
    assert_eq!(r.len(), 3);
}

#[test]
fn quick_open_new_terminal_matches_its_name() {
    let r = rows(&[], &[], "term");
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].0, Item::NewTerminal);
    assert!(rows(&[], &[], "zzz").is_empty());
}

#[test]
fn quick_open_file_row_splits_name_and_folder() {
    let r = rows(&[], &["src/ui/a.rs".into(), "Cargo.toml".into()], "x");
    assert_eq!((r[0].1.as_str(), r[0].2.as_str()), ("a.rs", "src/ui"));
    assert_eq!((r[1].1.as_str(), r[1].2.as_str()), ("Cargo.toml", "file"));
}

#[test]
fn quick_open_offers_a_url_row_first_for_an_address() {
    let r = rows(&[agent("t1", "localhost")], &[], "localhost:3000");
    assert_eq!(r[0].0, Item::Url("http://localhost:3000".into()));
    assert!(rows(&[], &[], "main.rs").iter().all(|x| !matches!(x.0, Item::Url(_))));
}
