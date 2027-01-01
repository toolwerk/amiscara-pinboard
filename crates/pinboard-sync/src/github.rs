//! Issues over the REST API of GitHub.

use pinboard_core::sync::{Access, Fields, Issue, Remark};
use serde_json::{Value, json};
use ureq::Agent;
use ureq::http::Request;

use crate::http::{Answer, Problem, header, send, text};

const NAME: &str = "GitHub";
/// Pages of 100 read at once; the rest follows with the next comparison.
const PAGES: usize = 20;

pub struct GitHub<'a> {
    agent: &'a Agent,
    base: String,
    authorization: String,
}

/// An issue as GitHub has it.
pub struct Seen {
    pub issue: Issue,
}

fn issue(v: &Value) -> Option<Seen> {
    // The list of issues contains the pull requests as well.
    if v["pull_request"].is_object() {
        return None;
    }
    let words = |name: &str| v[name].as_str().unwrap_or_default().to_owned();
    let fields = Fields { title: words("title"), body: words("body"), done: v["state"] == "closed", due: None }.only("issue");
    let url = Some(words("html_url")).filter(|u| u.starts_with("https://") || u.starts_with("http://127.0.0.1"))?;
    Some(Seen { issue: Issue { number: v["number"].as_i64()?, url, fields } })
}

/// A comment and the number of its issue.
fn remark(v: &Value) -> Option<(String, Remark)> {
    let words = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let issue = v["issue_url"].as_str()?.rsplit('/').next()?.to_owned();
    // An account that was deleted over there has no name.
    let author = v["user"]["login"].as_str().unwrap_or("ghost").to_owned();
    Some((issue, Remark { id: v["id"].as_i64()?.to_string(), author, body: words(&v["body"]), created_at: words(&v["created_at"]), updated_at: words(&v["updated_at"]) }))
}

impl<'a> GitHub<'a> {
    pub fn new(agent: &'a Agent, access: &Access) -> Self {
        Self { agent, base: access.url.clone(), authorization: format!("Bearer {}", access.secret) }
    }

    fn call(&self, method: &str, path: &str, body: Option<Value>) -> Answer<Value> {
        let request = Request::builder().method(method).uri(format!("{}{path}", self.base))
            .header("authorization", &self.authorization).header("accept", "application/vnd.github+json").header("x-github-api-version", "2022-11-28")
            .header("content-type", "application/json")
            .body(body.map(|b| b.to_string()).unwrap_or_default()).map_err(|_| Problem::Other("Das ist keine gültige Adresse.".into()))?;
        let (status, response) = send(self.agent, NAME, request)?;
        let limit = header(&response, "x-ratelimit-remaining").as_deref() == Some("0");
        let after = header(&response, "retry-after").and_then(|t| t.parse().ok());
        match status {
            204 => Ok(Value::Null),
            200..300 => serde_json::from_str(&text(NAME, response)?).map_err(|_| Problem::Other("GitHub hat keine lesbare Antwort gegeben.".into())),
            401 => Err(Problem::Refused("GitHub lehnt das Token ab. Vielleicht ist es abgelaufen.".into())),
            403 | 429 if limit || after.is_some() => Err(Problem::Wait(after.unwrap_or(900), "GitHub nimmt gerade keine weiteren Anfragen an, es geht später weiter.".into())),
            403 => Err(Problem::Other("Das Token darf das in diesem Repo nicht. Es braucht für „Issues“ Lesen und Schreiben.".into())),
            404 => Err(Problem::Missing),
            410 => Err(Problem::Other("Das Issue wurde bei GitHub gelöscht, oder in diesem Repo sind Issues ausgeschaltet.".into())),
            422 => Err(Problem::Other("GitHub nimmt die Angaben nicht an.".into())),
            _ => Err(Problem::Other(format!("GitHub meldet einen Fehler ({status})."))),
        }
    }

    /// Checks the token and lists the repositories used last.
    pub fn repos(&self) -> Answer<Value> {
        self.call("GET", "/user", None)?;
        let all = self.call("GET", "/user/repos?per_page=100&sort=pushed", None)?;
        let all = all.as_array().map(Vec::as_slice).unwrap_or_default();
        Ok(all.iter().filter(|r| r["has_issues"] == true && r["archived"] != true)
            .filter_map(|r| Some(json!({"id": r["full_name"].as_str()?, "name": r["full_name"].as_str()?, "public": r["private"] == false}))).collect())
    }

    /// Issues changed since a time, or all open ones. The flag says whether
    /// that was everything.
    pub fn list(&self, repo: &str, since: Option<&str>) -> Answer<(Vec<Seen>, Option<String>, bool)> {
        let query = match since {
            Some(t) => format!("state=all&sort=updated&direction=asc&since={}", t.replace(':', "%3A").replace('+', "%2B")),
            None => "state=open&sort=created&direction=asc".into(),
        };
        let (mut out, mut last) = (Vec::new(), None::<String>);
        for page in 1..=PAGES {
            let rows = self.call("GET", &format!("/repos/{repo}/issues?per_page=100&page={page}&{query}"), None)?;
            let rows = rows.as_array().cloned().unwrap_or_default();
            for r in &rows {
                if let Some(t) = r["updated_at"].as_str().filter(|t| last.as_deref().is_none_or(|l| *t > l)) {
                    last = Some(t.to_owned());
                }
            }
            out.extend(rows.iter().filter_map(issue));
            if rows.len() < 100 {
                return Ok((out, last, true));
            }
        }
        Ok((out, last, false))
    }

    pub fn get(&self, repo: &str, number: &str) -> Answer<Seen> {
        issue(&self.call("GET", &format!("/repos/{repo}/issues/{number}"), None)?).ok_or_else(|| Problem::Other("Das ist kein Issue, sondern ein Pull Request.".into()))
    }

    pub fn create(&self, repo: &str, f: &Fields) -> Answer<Seen> {
        issue(&self.call("POST", &format!("/repos/{repo}/issues"), Some(json!({"title": f.title, "body": f.body})))?).ok_or(Problem::Missing)
    }

    /// Sends only what differs, so nothing else over there is touched.
    pub fn change(&self, repo: &str, number: &str, old: &Fields, new: &Fields) -> Answer<Seen> {
        let mut body = json!({});
        if old.title != new.title { body["title"] = json!(new.title); }
        if old.body != new.body { body["body"] = json!(new.body); }
        if old.done != new.done { body["state"] = json!(if new.done { "closed" } else { "open" }); }
        issue(&self.call("PATCH", &format!("/repos/{repo}/issues/{number}"), Some(body))?).ok_or(Problem::Missing)
    }

    /// Comments of one issue, or those changed in a whole repository since a
    /// time. Each comes with the number of its issue.
    pub fn remarks(&self, repo: &str, issue: Option<&str>, since: Option<&str>) -> Answer<Vec<(String, Remark)>> {
        let path = issue.map_or_else(|| format!("/repos/{repo}/issues/comments"), |n| format!("/repos/{repo}/issues/{n}/comments"));
        let since = since.map(|t| format!("&sort=updated&direction=asc&since={}", t.replace(':', "%3A").replace('+', "%2B"))).unwrap_or_default();
        let mut out = Vec::new();
        for page in 1..=PAGES {
            let rows = self.call("GET", &format!("{path}?per_page=100&page={page}{since}"), None)?;
            let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
            out.extend(rows.iter().filter_map(remark));
            if rows.len() < 100 {
                break;
            }
        }
        Ok(out)
    }

    /// Writes a comment and gives its id.
    pub fn say(&self, repo: &str, issue: &str, text: &str) -> Answer<String> {
        let made = self.call("POST", &format!("/repos/{repo}/issues/{issue}/comments"), Some(json!({"body": text})))?;
        made["id"].as_i64().map(|i| i.to_string()).ok_or_else(|| Problem::Other("GitHub hat keine lesbare Antwort gegeben.".into()))
    }

    pub fn say_again(&self, repo: &str, id: &str, text: &str) -> Answer<()> {
        self.call("PATCH", &format!("/repos/{repo}/issues/comments/{id}"), Some(json!({"body": text}))).map(|_| ())
    }

    pub fn unsay(&self, repo: &str, id: &str) -> Answer<()> {
        self.call("DELETE", &format!("/repos/{repo}/issues/comments/{id}"), None).map(|_| ())
    }

    /// The issue of an attempt whose answer never came.
    pub fn find_made(&self, repo: &str, f: &Fields, since: &str) -> Answer<Option<Seen>> {
        let (all, _, _) = self.list(repo, Some(since))?;
        Ok(all.into_iter().find(|s| s.issue.fields.title == f.title && s.issue.fields.body == f.body))
    }
}
