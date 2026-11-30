//! An agent that reads or edits a file makes an open Files panel show that file (the panel is not opened for it).

use serde_json::Value;

use crate::workspace_app::DroverApp;

const FILE_TOOLS: [&str; 5] = ["Read", "Edit", "Write", "MultiEdit", "NotebookEdit"];

/// The file a live chat event works on: a `tool` item of a file tool. None for anything else.
pub fn agent_file_of(data: &Value) -> Option<String> {
    if data["op"].as_str()? != "item" || data["item"]["kind"].as_str()? != "tool" { return None }
    if !FILE_TOOLS.contains(&data["item"]["name"].as_str()?) { return None }
    let input = &data["item"]["input"];
    let path = input["file_path"].as_str().or_else(|| input["notebook_path"].as_str())?;
    (!path.is_empty()).then(|| path.to_string())
}

impl DroverApp {
    /// Show the file a chat event is working on, when the Files panel is open and the file is inside its folder.
    pub fn follow_agent_file(&mut self, data: &Value) {
        let Some(path) = agent_file_of(data) else { return };
        if self.panel() != Some(crate::views::View::Files) { return }
        let Some(chat_cwd) = data["chat"].as_str().and_then(|id| self.chat.chats.iter().find(|c| c.id == id)).map(|c| c.cwd.clone()) else { return };
        let Some(sc) = crate::views::panel::scope(self) else { return };
        if let Some(rel) = crate::path_refs::to_space_path(&path, &chat_cwd, &sc.cwd) {
            self.docs.want = Some((sc.key, rel, None, None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::agent_file_of;
    use serde_json::json;

    fn ev(name: &str, input: serde_json::Value) -> serde_json::Value {
        json!({"chat": "c", "op": "item", "item": {"id": "1", "kind": "tool", "name": name, "input": input}})
    }

    #[test]
    fn reads_the_file_of_file_tools() {
        assert_eq!(agent_file_of(&ev("Edit", json!({"file_path": "/a/b.rs"}))).as_deref(), Some("/a/b.rs"));
        assert_eq!(agent_file_of(&ev("NotebookEdit", json!({"notebook_path": "/a/n.ipynb"}))).as_deref(), Some("/a/n.ipynb"));
    }

    #[test]
    fn ignores_other_tools_and_events() {
        assert_eq!(agent_file_of(&ev("Grep", json!({"path": "/a"}))), None);
        assert_eq!(agent_file_of(&ev("Edit", json!({}))), None);
        assert_eq!(agent_file_of(&json!({"chat": "c", "op": "delta", "id": "1", "text": "x"})), None);
    }
}
