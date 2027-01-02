//! Todoist API v1 client (sync + task write endpoints).
//! HTTP uses `ureq` (blocking, no async runtime) with Windows Schannel via
//! `native-tls`; response parsing is pure and tested with fake JSON.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blink_core::{format_naive_datetime, normalize_due, Date, Priority, Task};
use serde_json::{json, Value};

const BASE: &str = "https://api.todoist.com/api/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiError {
    Unauthorized,
    RateLimited,
    Server(u16),
    Http(u16),
    Network,
    Tls,
    Timeout,
    Parse,
}

impl ApiError {
    pub fn message(self) -> &'static str {
        match self {
            ApiError::Unauthorized => "Token no válido",
            ApiError::RateLimited => "Demasiadas peticiones",
            ApiError::Network => "Sin conexión · datos guardados",
            ApiError::Tls => "Error TLS/SSL",
            ApiError::Timeout => "Tiempo de espera agotado",
            ApiError::Server(_) | ApiError::Http(_) | ApiError::Parse => "Error de Todoist",
        }
    }
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            // Do not keep idle TLS sockets/buffers in the resident process.
            .max_idle_connections(0)
            .build();
        config.into()
    })
}

fn classify_status(status: u16) -> Result<(), ApiError> {
    match status {
        200..=299 => Ok(()),
        401 | 403 => Err(ApiError::Unauthorized),
        429 => Err(ApiError::RateLimited),
        500..=599 => Err(ApiError::Server(status)),
        _ => Err(ApiError::Http(status)),
    }
}

fn log_sync_error(context: &str, err: &ApiError, status: Option<u16>) {
    // Log to %APPDATA%\Blink\blink.log (no token, no task data)
    if let Ok(log_path) = log_path() {
        if let Some(parent) = log_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let status_str = status
            .map(|s| s.to_string())
            .unwrap_or_else(|| "N/A".to_string());
        let line = format!(
            "[{}] {}: {:?} (HTTP {})\n",
            timestamp, context, err, status_str
        );
        let _ = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
    }
}

fn log_path() -> Result<PathBuf, ()> {
    std::env::var_os("APPDATA")
        .map(|p| PathBuf::from(p).join("Blink").join("blink.log"))
        .ok_or(())
}

fn classify_ureq_error(err: &ureq::Error) -> (ApiError, Option<u16>) {
    match err {
        ureq::Error::StatusCode(code) => (ApiError::Http(*code), Some(*code)),
        ureq::Error::Timeout(_) => (ApiError::Timeout, None),
        ureq::Error::Tls(_) | ureq::Error::NativeTls(_) => (ApiError::Tls, None),
        ureq::Error::Io(io_err) => {
            if matches!(io_err.kind(), std::io::ErrorKind::TimedOut) {
                (ApiError::Timeout, None)
            } else {
                (ApiError::Network, None)
            }
        }
        ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::Protocol(_)
        | ureq::Error::Http(_)
        | ureq::Error::BadUri(_)
        | ureq::Error::RedirectFailed
        | ureq::Error::InvalidProxyUrl
        | ureq::Error::BodyExceedsLimit(_)
        | ureq::Error::TooManyRedirects
        | ureq::Error::TlsRequired
        | ureq::Error::Other(_)
        | ureq::Error::BodyStalled
        | ureq::Error::RequireHttpsOnly(_)
        | ureq::Error::LargeResponseHeader(_, _)
        | ureq::Error::ConnectProxyFailed(_) => (ApiError::Network, None),
        _ => (ApiError::Network, None),
    }
}

fn request(path: &str, token: &str, body: Option<&str>) -> Result<String, ApiError> {
    let auth = format!("Bearer {token}");
    let req = agent()
        .post(format!("{BASE}{path}"))
        .header("Authorization", &auth)
        .header("Accept", "application/json");
    let result = match body {
        Some(body) => req.header("Content-Type", "application/json").send(body),
        None => req.send(""),
    };
    let mut response = match result {
        Ok(r) => r,
        Err(e) => {
            let (api_err, status) = classify_ureq_error(&e);
            log_sync_error("request_transport", &api_err, status);
            return Err(api_err);
        }
    };
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().map_err(|_e| {
        let err = ApiError::Network;
        log_sync_error("read_body", &err, Some(status));
        err
    })?;
    classify_status(status)?;
    Ok(text)
}

pub fn sync_request_body(sync_token: &str) -> String {
    json!({
        "sync_token": sync_token,
        "resource_types": ["items"],
    })
    .to_string()
}

pub fn quick_add_body(text: &str) -> String {
    json!({ "text": text }).to_string()
}

pub fn postpone_body(date: Date, minutes: Option<u16>) -> String {
    match minutes {
        Some(m) => json!({ "due_datetime": format_naive_datetime(date, m) }).to_string(),
        None => json!({ "due_date": date.format() }).to_string(),
    }
}

#[derive(Debug)]
pub struct SyncOutcome {
    pub tasks: Vec<Task>,
    pub sync_token: String,
}

fn item_id(item: &Value) -> Option<String> {
    match item.get("id")? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn item_priority(item: &Value) -> Priority {
    let value = item
        .get("priority")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .min(255) as u8;
    Priority::from_todoist(value)
}

fn item_due(item: &Value, local: &dyn Fn(i64) -> (Date, u16)) -> (Option<Date>, Option<u16>, bool) {
    let Some(due) = item.get("due").filter(|v| !v.is_null()) else {
        return (None, None, false);
    };
    let raw = due
        .get("date")
        .and_then(Value::as_str)
        .or_else(|| item.get("due_datetime").and_then(Value::as_str))
        .or_else(|| item.get("due_date").and_then(Value::as_str));
    let recurring = due
        .get("is_recurring")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    match raw.and_then(|text| normalize_due(text, local)) {
        Some(normalized) => (Some(normalized.date), normalized.minutes, recurring),
        None => (None, None, recurring),
    }
}

/// Parses a sync response and merges it with the cached tasks according to
/// `full_sync`: full replaces the cache, incremental updates/removes only
/// the reported items (checked/completed/deleted tasks disappear).
pub fn parse_sync_response(
    body: &str,
    current: &[Task],
    local: &dyn Fn(i64) -> (Date, u16),
) -> Result<SyncOutcome, ApiError> {
    let root: Value = serde_json::from_str(body).map_err(|_| ApiError::Parse)?;
    let root = root.as_object().ok_or(ApiError::Parse)?;
    let sync_token = root
        .get("sync_token")
        .and_then(Value::as_str)
        .ok_or(ApiError::Parse)?
        .to_string();
    let full_sync = root
        .get("full_sync")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut tasks: BTreeMap<String, Task> = if full_sync {
        BTreeMap::new()
    } else {
        current.iter().map(|t| (t.id.clone(), t.clone())).collect()
    };

    if let Some(items) = root.get("items").and_then(Value::as_array) {
        for item in items {
            let Some(id) = item_id(item) else {
                continue;
            };
            let gone = item
                .get("is_deleted")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || item
                    .get("checked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                || item
                    .get("completed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            if gone {
                tasks.remove(&id);
                continue;
            }
            let Some(title) = item.get("content").and_then(Value::as_str) else {
                continue;
            };
            let (due, due_minutes, recurring) = item_due(item, local);
            tasks.insert(
                id.clone(),
                Task {
                    id,
                    title: title.to_string(),
                    due,
                    due_minutes,
                    priority: item_priority(item),
                    completed: false,
                    recurring,
                },
            );
        }
    }

    Ok(SyncOutcome {
        tasks: tasks.into_values().collect(),
        sync_token,
    })
}

pub fn sync(
    token: &str,
    sync_token: &str,
    current: &[Task],
    local: &dyn Fn(i64) -> (Date, u16),
) -> Result<SyncOutcome, ApiError> {
    let body = sync_request_body(sync_token);
    let response = request("/sync", token, Some(&body))?;
    parse_sync_response(&response, current, local).inspect_err(|e| {
        log_sync_error("parse_sync_response", e, None);
    })
}

pub fn close_task(token: &str, id: &str) -> Result<(), ApiError> {
    request(&format!("/tasks/{id}/close"), token, None)
        .map(|_| ())
        .inspect_err(|e| {
            log_sync_error("close_task", e, None);
        })
}

pub fn postpone_task(
    token: &str,
    id: &str,
    date: Date,
    minutes: Option<u16>,
) -> Result<(), ApiError> {
    let body = postpone_body(date, minutes);
    request(&format!("/tasks/{id}"), token, Some(&body))
        .map(|_| ())
        .inspect_err(|e| {
            log_sync_error("postpone_task", e, None);
        })
}

pub fn quick_add(token: &str, text: &str) -> Result<(), ApiError> {
    let body = quick_add_body(text);
    request("/tasks/quick", token, Some(&body))
        .map(|_| ())
        .inspect_err(|e| {
            log_sync_error("quick_add", e, None);
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use blink_core::Date;

    fn fixed_local(instant: i64) -> (Date, u16) {
        // Deterministic test converter: Madrid-like +1h on 2027-01-02.
        let utc = Date::from_days(instant.div_euclid(86_400));
        let mins = ((instant.rem_euclid(86_400) / 60) + 60) % (24 * 60);
        let date = if instant.rem_euclid(86_400) / 60 + 60 >= 24 * 60 {
            utc.add_days(1)
        } else {
            utc
        };
        (date, mins as u16)
    }

    #[test]
    fn parses_full_sync_with_all_due_forms_and_priorities() {
        let body = r#"{
            "sync_token": "tok-2",
            "full_sync": true,
            "items": [
                {"id":"1","content":"Flotante","priority":4,"checked":false,
                 "due":{"date":"2027-01-02","timezone":null,"is_recurring":false}},
                {"id":"2","content":"Naive","priority":1,"checked":false,
                 "due":{"date":"2027-01-02T09:30:00","timezone":null,"is_recurring":true}},
                {"id":"3","content":"UTC","priority":3,"checked":false,
                 "due":{"date":"2027-01-02T08:30:00Z","timezone":"Europe/Madrid"}},
                {"id":"4","content":"Fuera","priority":4,"checked":true,
                 "due":{"date":"2027-01-02"}}
            ]
        }"#;
        let out = parse_sync_response(body, &[], &fixed_local).unwrap();
        assert_eq!(out.sync_token, "tok-2");
        assert_eq!(out.tasks.len(), 3);
        let by_id: BTreeMap<_, _> = out.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        assert_eq!(by_id["1"].due, Some(Date::new(2027, 1, 2)));
        assert_eq!(by_id["1"].due_minutes, None);
        assert_eq!(by_id["1"].priority, Priority::High);
        assert_eq!(by_id["2"].due_minutes, Some(9 * 60 + 30));
        assert!(by_id["2"].recurring);
        assert_eq!(by_id["3"].due, Some(Date::new(2027, 1, 2)));
        assert_eq!(by_id["3"].due_minutes, Some(9 * 60 + 30));
        assert_eq!(by_id["3"].priority, Priority::Medium);
    }

    #[test]
    fn incremental_updates_changed_items_and_removes_checked_ones() {
        let current = vec![
            Task {
                id: "a".into(),
                title: "Intacta".into(),
                due: Some(Date::new(2027, 1, 2)),
                due_minutes: None,
                priority: Priority::Normal,
                completed: false,
                recurring: false,
            },
            Task {
                id: "b".into(),
                title: "Vieja".into(),
                due: None,
                due_minutes: None,
                priority: Priority::Normal,
                completed: false,
                recurring: false,
            },
            Task {
                id: "c".into(),
                title: "Completar".into(),
                due: None,
                due_minutes: None,
                priority: Priority::Normal,
                completed: false,
                recurring: false,
            },
        ];
        let body = r#"{
            "sync_token": "tok-3",
            "full_sync": false,
            "items": [
                {"id":"b","content":"Nueva","priority":1,
                 "due":{"date":"2027-01-03T10:00:00","is_recurring":false}},
                {"id":"c","content":"Completar","checked":true},
                {"id":"d","content":"Borrada","is_deleted":true}
            ]
        }"#;
        let out = parse_sync_response(body, &current, &fixed_local).unwrap();
        assert_eq!(
            out.tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        let b = out.tasks.iter().find(|t| t.id == "b").unwrap();
        assert_eq!(b.title, "Nueva");
        assert_eq!(b.due_minutes, Some(10 * 60));
    }

    #[test]
    fn incremental_with_no_items_keeps_cache() {
        let current = vec![Task {
            id: "a".into(),
            title: "Sigue".into(),
            due: None,
            due_minutes: None,
            priority: Priority::Normal,
            completed: false,
            recurring: false,
        }];
        let out = parse_sync_response(
            r#"{"sync_token":"t","full_sync":false,"items":[]}"#,
            &current,
            &fixed_local,
        )
        .unwrap();
        assert_eq!(out.tasks, current);
    }

    #[test]
    fn rejects_invalid_json_or_missing_token() {
        assert_eq!(
            parse_sync_response("{}", &[], &fixed_local).unwrap_err(),
            ApiError::Parse
        );
        assert_eq!(
            parse_sync_response("not json", &[], &fixed_local).unwrap_err(),
            ApiError::Parse
        );
    }

    #[test]
    fn classifies_http_status_without_leaking_tokens() {
        assert_eq!(classify_status(204), Ok(()));
        assert_eq!(classify_status(401), Err(ApiError::Unauthorized));
        assert_eq!(classify_status(403), Err(ApiError::Unauthorized));
        assert_eq!(classify_status(429), Err(ApiError::RateLimited));
        assert_eq!(classify_status(503), Err(ApiError::Server(503)));
        assert_eq!(classify_status(400), Err(ApiError::Http(400)));
        assert!(!ApiError::Unauthorized.message().is_empty());
    }

    #[test]
    fn builds_request_bodies_as_expected() {
        assert!(sync_request_body("*").contains("\"sync_token\":\"*\""));
        assert!(quick_add_body("mañana a las 9 p1").contains("mañana a las 9 p1"));
        assert_eq!(
            postpone_body(Date::new(2027, 1, 3), None),
            r#"{"due_date":"2027-01-03"}"#
        );
        assert_eq!(
            postpone_body(Date::new(2027, 1, 3), Some(9 * 60 + 5)),
            r#"{"due_datetime":"2027-01-03T09:05:00"}"#
        );
    }
}
