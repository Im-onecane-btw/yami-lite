//! Крошечная замена ureq тем же curl, что и у шелла: TLS-стек не попадает в бинарник, а
//! память на запрос берёт короткоживущий процесс. Набор методов — ровно тот, что зовут
//! провайдеры (get/post, query, header, call, send_json, body_mut().read_json()).
//! Адрес, заголовки (там бывают ключи API) и тело уходят в curl через stdin (`--config -`),
//! а не в argv: их не видно в списке процессов.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Ответ больше этого — ошибка (курсы ЦБ ~30 КБ, перевод — единицы КБ).
const MAX_BODY: u64 = 4 << 20;

#[derive(Clone, Debug)]
pub struct Agent {
    timeout: Duration,
    status_err: bool,
}

pub struct Builder(Agent);

impl Agent {
    pub fn config_builder() -> Builder {
        Builder(Agent {
            timeout: Duration::from_secs(30),
            status_err: true,
        })
    }
    pub fn get(&self, url: &str) -> Request {
        Request::new(self.clone(), "GET", url)
    }
    pub fn post(&self, url: &str) -> Request {
        Request::new(self.clone(), "POST", url)
    }
}

impl Builder {
    pub fn timeout_global(mut self, t: Option<Duration>) -> Self {
        if let Some(t) = t {
            self.0.timeout = t;
        }
        self
    }
    pub fn http_status_as_error(mut self, on: bool) -> Self {
        self.0.status_err = on;
        self
    }
    pub fn build(self) -> Self {
        self
    }
    pub fn new_agent(self) -> Agent {
        self.0
    }
}

pub struct Request {
    agent: Agent,
    method: &'static str,
    url: String,
    query: Vec<(String, String)>,
    headers: Vec<String>,
}

#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub struct Response {
    body: Body,
}

pub struct Body(Vec<u8>);

impl Response {
    pub fn body_mut(&mut self) -> &mut Body {
        &mut self.body
    }
}

impl Body {
    pub fn read_json<T: serde::de::DeserializeOwned>(&mut self) -> Result<T, Error> {
        serde_json::from_slice(&self.0).map_err(|e| Error(format!("bad JSON: {e}")))
    }
    pub fn read_to_string(&mut self) -> Result<String, Error> {
        String::from_utf8(std::mem::take(&mut self.0)).map_err(|_| Error("not UTF-8".into()))
    }
}

impl Request {
    fn new(agent: Agent, method: &'static str, url: &str) -> Self {
        Self {
            agent,
            method,
            url: url.to_owned(),
            query: Vec::new(),
            headers: Vec::new(),
        }
    }
    pub fn query(mut self, k: &str, v: &str) -> Self {
        self.query.push((k.to_owned(), v.to_owned()));
        self
    }
    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.push(format!("{k}: {v}"));
        self
    }
    pub fn call(self) -> Result<Response, Error> {
        self.run(None)
    }
    pub fn send_json(mut self, v: serde_json::Value) -> Result<Response, Error> {
        self.headers.push("Content-Type: application/json".into());
        self.run(Some(v.to_string()))
    }

    fn full_url(&self) -> String {
        if self.query.is_empty() {
            return self.url.clone();
        }
        let q: Vec<String> = self
            .query
            .iter()
            .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
            .collect();
        let sep = if self.url.contains('?') { '&' } else { '?' };
        format!("{}{sep}{}", self.url, q.join("&"))
    }

    /// Конфиг curl для stdin: каждое значение — строка в кавычках с экранированием.
    fn config(&self, body: Option<&str>) -> String {
        let mut c = format!(
            "url = {}\nrequest = {}\n",
            quote(&self.full_url()),
            self.method
        );
        for h in &self.headers {
            c.push_str(&format!("header = {}\n", quote(h)));
        }
        if let Some(b) = body {
            c.push_str(&format!("data-binary = {}\n", quote(b)));
        }
        c
    }

    fn run(self, body: Option<String>) -> Result<Response, Error> {
        let secs = self.agent.timeout.as_secs_f32().max(1.0);
        let mut cmd = Command::new("curl");
        cmd.args([
            "-sS",
            "-L",
            "--max-redirs",
            "3",
            "--proto",
            "=https,http",
            "--compressed",
        ])
        .arg("--max-time")
        .arg(format!("{secs:.1}"))
        .arg("--max-filesize")
        .arg(MAX_BODY.to_string())
        .args(["--config", "-"]);
        if self.agent.status_err {
            cmd.arg("-f");
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| Error(format!("curl: {e}")))?;
        let conf = self.config(body.as_deref());
        if let Some(mut si) = child.stdin.take() {
            let _ = si.write_all(conf.as_bytes());
        }
        let out = child
            .wait_with_output()
            .map_err(|e| Error(format!("curl: {e}")))?;
        if !out.status.success() {
            let msg = String::from_utf8_lossy(&out.stderr);
            let msg = msg.trim().trim_start_matches("curl: ");
            return Err(Error(if msg.is_empty() {
                format!("curl exit {}", out.status.code().unwrap_or(-1))
            } else {
                msg.to_owned()
            }));
        }
        Ok(Response {
            body: Body(out.stdout),
        })
    }
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_text() {
        let a = Agent::config_builder().build().new_agent();
        let r = a
            .get("https://x.test/a")
            .query("q", "привет & \"мир\"")
            .header("Authorization", "Key a\"b");
        let c = r.config(Some("{\"t\":\"a\\nb\"}"));
        assert!(c.contains("url = \"https://x.test/a?q=%D0%BF%D1%80%D0%B8%D0%B2%D0%B5%D1%82%20%26%20%22%D0%BC%D0%B8%D1%80%22\""));
        assert!(c.contains("header = \"Authorization: Key a\\\"b\""));
        assert!(c.contains("data-binary = \"{\\\"t\\\":\\\"a\\\\nb\\\"}\""));
    }
}
