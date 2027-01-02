//! Asks the language model the server has been given: Claude, or anything
//! with the interface of OpenAI, such as Ollama in the own network. What is
//! asked and what becomes of the answer is decided in
//! [`pinboard_core::ops::ai`]; this crate only talks to the service.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::Arc;
use std::time::Duration;

use pinboard_core::Core;
use pinboard_core::ops::ai::{Question, Service};
use serde_json::{Value, json};
use ureq::Agent;

const EVERY: Duration = Duration::from_secs(1);
/// A model on a small computer takes its time.
const PATIENCE: Duration = Duration::from_secs(300);
/// One slow answer does not hold up everybody.
const AT_ONCE: usize = 3;
const TIDY: u32 = 3600;

pub struct Handle {
    stop: Sender<()>,
    thread: std::thread::JoinHandle<()>,
}

impl Handle {
    /// Does not wait for an answer that is under way: after the next start
    /// it counts as failed.
    pub fn stop(self) {
        let _ = self.stop.send(());
        let _ = self.thread.join();
    }
}

pub fn start(core: Arc<Core>) -> std::io::Result<Handle> {
    let (stop, stopped) = channel();
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(PATIENCE))
        .timeout_connect(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        // The key must not end up elsewhere.
        .max_redirects(0)
        .user_agent(concat!("Amiscara-Pinboard/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let thread = std::thread::Builder::new().name("ai".into()).spawn(move || {
        let busy = Arc::new(AtomicUsize::new(0));
        let mut rounds = 0;
        loop {
            if rounds % TIDY == 0 && let Err(e) = core.ai_tidy(rounds == 0) {
                tracing::error!(error = %e, "old questions could not be removed");
            }
            rounds = rounds.wrapping_add(1).max(1);
            while busy.load(Ordering::SeqCst) < AT_ONCE {
                let question = match core.ai_next() {
                    Ok(Some(q)) => q,
                    Ok(None) => break,
                    Err(e) => {
                        tracing::error!(error = %e, "the next question could not be read");
                        break;
                    }
                };
                busy.fetch_add(1, Ordering::SeqCst);
                let (core, agent, free) = (core.clone(), agent.clone(), busy.clone());
                let started = std::thread::Builder::new().name("ai-question".into()).spawn(move || {
                    let answer = ask(&agent, &question);
                    if let Err(e) = core.ai_done(&question.job, &question.kind, answer) {
                        tracing::error!(error = %e, "an answer could not be written down");
                    }
                    free.fetch_sub(1, Ordering::SeqCst);
                });
                if started.is_err() {
                    busy.fetch_sub(1, Ordering::SeqCst);
                }
            }
            match stopped.recv_timeout(EVERY) {
                Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    })?;
    Ok(Handle { stop, thread })
}

/// The answer in the form that was asked for, or words for people.
pub fn ask(agent: &Agent, q: &Question) -> Result<Value, String> {
    if q.service.kind == "anthropic" { claude(agent, q) } else { openai(agent, q) }
}

fn post(agent: &Agent, service: &Service, path: &str, headers: &[(&str, &str)], body: &Value) -> Result<(u16, Value), String> {
    let mut request = agent.post(format!("{}{path}", service.url)).header("content-type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut response = request.send(body.to_string()).map_err(|e| {
        tracing::info!(error = %e, "the AI service did not answer");
        match e {
            ureq::Error::Timeout(_) => "Die KI antwortet zu langsam.".to_owned(),
            ureq::Error::HostNotFound => "Die Adresse der KI gibt es nicht.".to_owned(),
            _ => "Die KI ist nicht erreichbar.".to_owned(),
        }
    })?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

fn problem(service: &Service, status: u16, body: &Value) -> String {
    let said: String = body["error"]["message"].as_str().or(body["error"].as_str()).unwrap_or_default().chars().filter(|c| !c.is_control()).take(300).collect();
    tracing::info!(status, said, "the AI service refused");
    match status {
        401 | 403 => "Die KI nimmt den API-Schlüssel nicht an.".into(),
        404 => format!("Das Modell „{}“ oder die Adresse gibt es beim Dienst nicht.", service.model),
        429 | 529 => "Die KI ist gerade überlastet, oder das Kontingent ist aufgebraucht. Versuch es später noch einmal.".into(),
        300..=399 => "Die KI leitet auf eine andere Adresse um. Bitte die endgültige Adresse eintragen.".into(),
        500.. => "Die KI hat gerade eine Störung. Versuch es später noch einmal.".into(),
        _ if said.is_empty() => format!("Die KI hat die Anfrage abgelehnt (Status {status})."),
        _ => format!("Die KI hat die Anfrage abgelehnt: {said}"),
    }
}

fn claude(agent: &Agent, q: &Question) -> Result<Value, String> {
    let body = json!({
        "model": q.service.model, "max_tokens": 16000, "system": q.system,
        "messages": [{"role": "user", "content": q.content}],
        "output_config": {"format": {"type": "json_schema", "schema": q.schema}},
    });
    let (status, answer) = post(agent, &q.service, "/v1/messages", &[("x-api-key", &q.service.key), ("anthropic-version", "2026-10-21")], &body)?;
    if status != 200 {
        return Err(problem(&q.service, status, &answer));
    }
    match answer["stop_reason"].as_str() {
        Some("refusal") => return Err("Die KI möchte das nicht beantworten.".into()),
        Some("max_tokens") => return Err(TOO_LONG.into()),
        _ => {}
    }
    let text: String = answer["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
    read(&text)
}

const TOO_LONG: &str = "Die Antwort der KI ist zu lang geworden. Versuch es mit weniger Text.";

fn openai(agent: &Agent, q: &Question) -> Result<Value, String> {
    let bearer = format!("Bearer {}", q.service.key);
    let headers: &[(&str, &str)] = if q.service.key.is_empty() { &[] } else { &[("authorization", &bearer)] };
    // Not every server keeps to the form by itself, so it is told as well.
    let system = format!("{}\n\nAnswer only with JSON that follows this schema, without any other text:\n{}", q.system, q.schema);
    let mut body = json!({
        "model": q.service.model, "stream": false,
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": q.content}],
        "response_format": {"type": "json_schema", "json_schema": {"name": "answer", "strict": true, "schema": q.schema}},
    });
    let (mut status, mut answer) = post(agent, &q.service, "/chat/completions", headers, &body)?;
    if matches!(status, 400 | 422)
        && let Some(b) = body.as_object_mut()
    {
        b.remove("response_format");
        (status, answer) = post(agent, &q.service, "/chat/completions", headers, &body)?;
    }
    if status != 200 {
        return Err(problem(&q.service, status, &answer));
    }
    let choice = &answer["choices"][0];
    if choice["finish_reason"] == "length" {
        return Err(TOO_LONG.into());
    }
    if choice["message"]["refusal"].is_string() {
        return Err("Die KI möchte das nicht beantworten.".into());
    }
    read(choice["message"]["content"].as_str().unwrap_or_default())
}

/// Some models think aloud first or put a fence around the answer.
fn read(text: &str) -> Result<Value, String> {
    let text = text.rsplit_once("</think>").map_or(text, |(_, rest)| rest).trim();
    let inner = text.find('{').zip(text.rfind('}')).filter(|(a, b)| a < b).map_or(text, |(a, b)| &text[a..=b]);
    serde_json::from_str(inner).map_err(|_| "Die Antwort der KI war nicht zu gebrauchen. Versuch es noch einmal.".into())
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn answers_are_found_in_what_models_say() {
        assert_eq!(read("<think>{hm}</think>\n```json\n{\"text\": \"ok\"}\n```").ok().and_then(|v| v["text"].as_str().map(str::to_owned)).as_deref(), Some("ok"));
        assert!(read("Gern! Hier ist nichts.").is_err());
    }
}
