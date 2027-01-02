//! Small JSON cache in `%APPDATA%\Blink\cache.json`: tasks, sync token and
//! last successful sync time. Never contains the Todoist token.

use std::fs;
use std::path::{Path, PathBuf};

use blink_core::{Date, Priority, Task};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheData {
    pub sync_token: String,
    pub tasks: Vec<Task>,
    pub last_sync: Option<i64>,
}

pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("Blink").join("cache.json"))
}

fn priority_code(priority: Priority) -> u8 {
    match priority {
        Priority::High => 4,
        Priority::Medium => 3,
        Priority::Normal => 1,
    }
}

pub fn encode(data: &CacheData) -> String {
    let tasks: Vec<Value> = data
        .tasks
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "title": t.title,
                "due": t.due.map(Date::format),
                "due_minutes": t.due_minutes,
                "priority": priority_code(t.priority),
                "recurring": t.recurring,
            })
        })
        .collect();
    json!({
        "version": 1,
        "sync_token": data.sync_token,
        "last_sync": data.last_sync,
        "tasks": tasks,
    })
    .to_string()
}

pub fn decode(text: &str) -> Option<CacheData> {
    let root: Value = serde_json::from_str(text).ok()?;
    if root.get("version")?.as_u64()? != 1 {
        return None;
    }
    let sync_token = root.get("sync_token")?.as_str()?.to_string();
    let last_sync = root.get("last_sync").and_then(Value::as_i64);
    let mut tasks = Vec::new();
    for item in root.get("tasks")?.as_array()? {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let due = item
            .get("due")
            .and_then(Value::as_str)
            .and_then(Date::parse);
        let due_minutes = item
            .get("due_minutes")
            .and_then(Value::as_u64)
            .and_then(|v| u16::try_from(v).ok());
        let priority = item
            .get("priority")
            .and_then(Value::as_u64)
            .map(|v| Priority::from_todoist(v.min(255) as u8))
            .unwrap_or(Priority::Normal);
        let recurring = item
            .get("recurring")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        tasks.push(Task {
            id: id.to_string(),
            title: title.to_string(),
            due,
            due_minutes,
            priority,
            completed: false,
            recurring,
        });
    }
    Some(CacheData {
        sync_token,
        tasks,
        last_sync,
    })
}

pub fn load_from(path: &Path) -> Option<CacheData> {
    let text = fs::read_to_string(path).ok()?;
    decode(&text)
}

pub fn save_to(path: &Path, data: &CacheData) -> bool {
    let Some(dir) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    // Write to a sibling temp file and swap it in so a crash cannot leave a
    // truncated cache behind.
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, encode(data)).is_err() {
        return false;
    }
    fs::rename(&tmp, path).is_ok()
}

pub fn load() -> Option<CacheData> {
    load_from(&default_path()?)
}

pub fn save(data: &CacheData) -> bool {
    default_path().is_some_and(|p| save_to(&p, data))
}

pub fn clear() {
    if let Some(path) = default_path() {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_tasks_and_token_without_credentials() {
        let data = CacheData {
            sync_token: "tok-123".into(),
            last_sync: Some(1_800_000_000),
            tasks: vec![
                Task {
                    id: "a".into(),
                    title: "Repasar apuntes".into(),
                    due: Some(Date::new(2027, 1, 2)),
                    due_minutes: Some(9 * 60 + 30),
                    priority: Priority::High,
                    completed: false,
                    recurring: true,
                },
                Task {
                    id: "b".into(),
                    title: "Sin fecha".into(),
                    due: None,
                    due_minutes: None,
                    priority: Priority::Normal,
                    completed: false,
                    recurring: false,
                },
            ],
        };
        let text = encode(&data);
        assert!(!text.contains("Bearer"));
        assert_eq!(decode(&text), Some(data));
    }

    #[test]
    fn rejects_garbage_and_wrong_version() {
        assert_eq!(decode("not json"), None);
        assert_eq!(decode(r#"{"version":2,"sync_token":"x","tasks":[]}"#), None);
    }

    #[test]
    fn saves_and_loads_from_a_path() {
        let dir = std::env::temp_dir().join(format!("blink-cache-test-{}", std::process::id()));
        let path = dir.join("cache.json");
        let data = CacheData {
            sync_token: "s".into(),
            tasks: Vec::new(),
            last_sync: Some(42),
        };
        assert!(save_to(&path, &data));
        assert_eq!(load_from(&path), Some(data));
        let _ = fs::remove_dir_all(&dir);
    }
}
