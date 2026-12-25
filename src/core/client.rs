use std::time::Duration;

use serde_json::{json, Value};

use crate::core::config::Config;
use crate::core::model::{
    percent_encode_query, resolve_timer_prefix, ClientInfo, ExportResponse, LogResponse,
    StopResponse, SummaryResponse, Timer,
};

pub struct ApiClient {
    agent: ureq::Agent,
    config: Config,
}

impl ApiClient {
    pub fn new(config: Config) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .build();
        Self { agent, config }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    fn require_key(&self, op: &str) -> Result<&str, String> {
        self.config
            .api_key
            .as_ref()
            .map(|k| k.as_str())
            .ok_or_else(|| format!("MULTICLOCK_API_KEY required for {op}"))
    }

    fn request_json(
        &self,
        method: &str,
        path: &str,
        auth_op: Option<&str>,
        payload: Option<&Value>,
    ) -> Result<Value, String> {
        let url = format!("{}{}", self.config.base_url, path);
        let mut req = self.agent.request(method, &url);
        if let Some(op) = auth_op {
            let key = self.require_key(op)?;
            req = req.set("X-API-Key", key);
        } else if let Some(key) = &self.config.api_key {
            req = req.set("X-API-Key", key.as_str());
        }

        let resp = if let Some(body) = payload {
            req.set("Content-Type", "application/json")
                .send_json(body.clone())
        } else {
            req.call()
        };

        match resp {
            Ok(ok) => {
                let text = ok.into_string().map_err(|e| format!("read body: {e}"))?;
                if text.trim().is_empty() {
                    Ok(Value::Object(Default::default()))
                } else {
                    serde_json::from_str(&text).map_err(|e| format!("invalid JSON: {e}"))
                }
            }
            Err(ureq::Error::Status(code, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                if let Ok(v) = serde_json::from_str::<Value>(&body) {
                    if let Some(err) = v.get("error").and_then(Value::as_str) {
                        return Err(err.to_string());
                    }
                }
                Err(format!("HTTP {code}: {body}"))
            }
            Err(ureq::Error::Transport(t)) => Err(format!("network error: {t}")),
        }
    }

    pub fn list_timers(&self) -> Result<Vec<Timer>, String> {
        let val = self.request_json("GET", "/api/timers", None, None)?;
        let arr = if let Some(t) = val.get("timers") {
            t.clone()
        } else if val.is_array() {
            val
        } else {
            return Err("unexpected response format for /api/timers".to_string());
        };
        serde_json::from_value(arr).map_err(|e| format!("parse timers: {e}"))
    }

    pub fn list_clients(&self) -> Result<Vec<ClientInfo>, String> {
        let val = self.request_json("GET", "/api/clients", None, None)?;
        let arr = if let Some(c) = val.get("clients") {
            c.clone()
        } else if val.is_array() {
            val
        } else {
            return Err("unexpected response format for /api/clients".to_string());
        };
        serde_json::from_value(arr).map_err(|e| format!("parse clients: {e}"))
    }

    pub fn resolve_timer_id(&self, prefix: &str) -> Result<String, String> {
        if prefix.len() >= 36 {
            return Ok(prefix.to_string());
        }
        let timers = self.list_timers()?;
        resolve_timer_prefix(&timers, prefix).map(ToString::to_string)
    }

    pub fn start_timer(
        &self,
        client_name: &str,
        task_description: &str,
        hourly_rate: f64,
        notes: Option<&str>,
    ) -> Result<String, String> {
        let mut obj = json!({
            "client_name": client_name,
            "task_description": task_description,
            "hourly_rate": hourly_rate,
        });
        if let Some(n) = notes {
            obj["notes"] = json!(n);
        }
        let val = self.request_json("POST", "/api/timers", Some("start"), Some(&obj))?;
        val.get("timer_id")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| "response missing timer_id".to_string())
    }

    pub fn stop_timer(&self, id_or_prefix: &str) -> Result<StopResponse, String> {
        let id = self.resolve_timer_id(id_or_prefix)?;
        let val = self.request_json("DELETE", &format!("/api/timers/{id}"), Some("stop"), None)?;
        serde_json::from_value(val).map_err(|e| format!("parse stop response: {e}"))
    }

    pub fn pause_timer(&self, id_or_prefix: &str) -> Result<String, String> {
        let id = self.resolve_timer_id(id_or_prefix)?;
        self.request_json(
            "POST",
            &format!("/api/timers/{id}/pause"),
            Some("pause"),
            Some(&json!({})),
        )?;
        Ok(id)
    }

    pub fn resume_timer(&self, id_or_prefix: &str) -> Result<String, String> {
        let id = self.resolve_timer_id(id_or_prefix)?;
        self.request_json(
            "POST",
            &format!("/api/timers/{id}/resume"),
            Some("resume"),
            Some(&json!({})),
        )?;
        Ok(id)
    }

    pub fn archive_timer(&self, id_or_prefix: &str) -> Result<String, String> {
        let id = self.resolve_timer_id(id_or_prefix)?;
        self.request_json(
            "POST",
            &format!("/api/timers/{id}/archive"),
            Some("archive"),
            Some(&json!({})),
        )?;
        Ok(id)
    }

    pub fn unarchive_timer(&self, id_or_prefix: &str) -> Result<String, String> {
        let id = self.resolve_timer_id(id_or_prefix)?;
        self.request_json(
            "POST",
            &format!("/api/timers/{id}/unarchive"),
            Some("unarchive"),
            Some(&json!({})),
        )?;
        Ok(id)
    }

    pub fn pause_all(&self) -> Result<Value, String> {
        self.request_json(
            "POST",
            "/api/timers/pause-all",
            Some("pause-all"),
            Some(&json!({})),
        )
    }

    pub fn resume_all(&self) -> Result<Value, String> {
        self.request_json(
            "POST",
            "/api/timers/resume-all",
            Some("resume-all"),
            Some(&json!({})),
        )
    }

    pub fn edit_timer(
        &self,
        id_or_prefix: &str,
        desc: Option<&str>,
        notes: Option<&str>,
        rate: Option<f64>,
    ) -> Result<String, String> {
        if desc.is_none() && notes.is_none() && rate.is_none() {
            return Err("provide at least one of --desc, --notes, or --rate".to_string());
        }
        let id = self.resolve_timer_id(id_or_prefix)?;
        let mut map = serde_json::Map::new();
        if let Some(d) = desc {
            map.insert("task_description".to_string(), json!(d));
        }
        if let Some(n) = notes {
            map.insert("notes".to_string(), json!(n));
        }
        if let Some(r) = rate {
            map.insert("hourly_rate".to_string(), json!(r));
        }
        self.request_json(
            "PATCH",
            &format!("/api/timers/{id}"),
            Some("edit"),
            Some(&Value::Object(map)),
        )?;
        Ok(id)
    }

    pub fn log_session(
        &self,
        client_name: &str,
        task_description: &str,
        hourly_rate: f64,
        duration_minutes: f64,
        date: Option<&str>,
        notes: Option<&str>,
    ) -> Result<LogResponse, String> {
        let mut obj = json!({
            "client_name": client_name,
            "task_description": task_description,
            "hourly_rate": hourly_rate,
            "duration_minutes": duration_minutes,
        });
        if let Some(d) = date {
            obj["date"] = json!(d);
        }
        if let Some(n) = notes {
            obj["notes"] = json!(n);
        }
        let val = self.request_json("POST", "/api/log", Some("log"), Some(&obj))?;
        serde_json::from_value(val).map_err(|e| format!("parse log response: {e}"))
    }

    pub fn summary(
        &self,
        from_date: &str,
        to_date: &str,
        group_by: &str,
    ) -> Result<SummaryResponse, String> {
        let path = format!(
            "/api/summary?from_date={}&to_date={}&group_by={}",
            percent_encode_query(from_date),
            percent_encode_query(to_date),
            percent_encode_query(group_by),
        );
        let val = self.request_json("GET", &path, None, None)?;
        serde_json::from_value(val).map_err(|e| format!("parse summary response: {e}"))
    }

    pub fn export_csv(
        &self,
        from_date: &str,
        to_date: &str,
        client_name: Option<&str>,
    ) -> Result<ExportResponse, String> {
        let mut path = format!(
            "/api/export?from_date={}&to_date={}",
            percent_encode_query(from_date),
            percent_encode_query(to_date),
        );
        if let Some(cn) = client_name {
            path.push_str("&client_name=");
            path.push_str(&percent_encode_query(cn));
        }
        let val = self.request_json("GET", &path, None, None)?;
        serde_json::from_value(val).map_err(|e| format!("parse export response: {e}"))
    }
}
