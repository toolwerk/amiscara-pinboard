//! From the bytes of a mail to what the board needs to know.

use mail_parser::{MessageParser, MessageRef, PartKind};
use pinboard_core::ops::mail::Arrived;

/// Pictures this small in the text are logos and counters.
const LOGO: usize = 12 * 1024;

pub fn mail(raw: &[u8], authserv: &str) -> Option<Arrived> {
    let message = MessageParser::default().parse(raw)?;
    let m = message.root();
    let header = |name: &str| m.headers().iter().find(|h| h.raw_name().eq_ignore_ascii_case(name)).map(|h| String::from_utf8_lossy(h.raw_value()).trim().to_owned());
    let senders: Vec<(String, String)> = m.all_from().flat_map(|l| l.mailboxes().map(|b| (b.name().unwrap_or_default().to_owned(), b.address().unwrap_or_default().to_lowercase())).collect::<Vec<_>>()).collect();
    let (from_name, from) = senders.first().cloned().unwrap_or_default();
    let verified = if senders.len() == 1 {
        let results: Vec<String> = m.headers().iter().filter(|h| h.raw_name().eq_ignore_ascii_case("Authentication-Results")).map(|h| String::from_utf8_lossy(h.raw_value()).into_owned()).collect();
        genuine(&results, authserv, &from)
    } else {
        Err("Die Mail nennt nicht genau einen Absender.".into())
    };
    let mut to: Vec<String> = m.all_to().chain(m.all_cc()).flat_map(|l| l.mailboxes().filter_map(|b| b.address().map(str::to_owned)).collect::<Vec<_>>()).collect();
    for name in ["Delivered-To", "X-Original-To", "Envelope-To", "X-Envelope-To", "X-Forwarded-To"] {
        to.extend(m.headers().iter().filter(|h| h.raw_name().eq_ignore_ascii_case(name)).flat_map(|h| {
            String::from_utf8_lossy(h.raw_value()).split([',', ' ', '<', '>', '\r', '\n', '\t']).filter(|a| a.contains('@')).map(str::to_owned).collect::<Vec<_>>()
        }));
    }
    let list = |l: Option<mail_parser::TextList<'_>>| l.into_iter().flat_map(|l| l.iter().map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut answers = list(m.in_reply_to());
    // The last one is the closest.
    answers.extend(list(m.references()).into_iter().rev().take(50));
    let low = |name: &str| header(name).unwrap_or_default().to_lowercase();
    let automatic = !matches!(low("Auto-Submitted").split(';').next().unwrap_or_default().trim(), "" | "no")
        || matches!(low("Precedence").as_str(), "auto_reply" | "junk")
        || header("X-Autoreply").is_some()
        || low("Return-Path") == "<>"
        || m.is_content_type("multipart", "report");
    Some(Arrived {
        message_id: m.message_id().map(str::to_owned).unwrap_or_else(|| format!("{}{}{}", from, header("Date").unwrap_or_default(), m.subject().unwrap_or_default())),
        answers,
        to,
        from,
        from_name,
        verified,
        automatic,
        subject: m.subject().unwrap_or_default().to_owned(),
        text: text(m),
        files: files(m),
    })
}

fn text(m: MessageRef<'_>) -> String {
    let mut out = Vec::new();
    for part in m.text_body() {
        let Some(t) = part.text() else { continue };
        out.push(if matches!(part.kind(), PartKind::Html) { from_html(&t) } else { t.into_owned() });
    }
    out.join("\n\n").trim().to_owned()
}

fn files(m: MessageRef<'_>) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for part in m.attachments() {
        if let Some(inner) = part.nested() {
            out.push((format!("{}.eml", inner.subject().unwrap_or("Weitergeleitete Mail").replace(['/', '\\'], " ")), part.raw_body().to_vec()));
            continue;
        }
        let bytes = part.decoded().into_owned();
        let inline = part.content_id().is_some() || part.is_inline();
        if part.is_multipart() || inline && bytes.len() < LOGO && part.content_type().is_some_and(|c| c.ctype().eq_ignore_ascii_case("image")) {
            continue;
        }
        out.push((part.attachment_name().unwrap_or_default().to_owned(), bytes));
    }
    out
}

// ---- who has sent it

/// Words of a header (RFC 8601): comments are dropped, and what stands in
/// quotes stays one word, whatever it holds.
fn words(text: &str) -> Vec<Vec<String>> {
    let (mut all, mut entry, mut word) = (Vec::new(), Vec::new(), String::new());
    let (mut depth, mut quote, mut skip) = (0u32, false, false);
    for c in text.chars() {
        if skip {
            skip = false;
            if depth == 0 {
                word.push(c);
            }
            continue;
        }
        match c {
            '\\' if quote || depth > 0 => skip = true,
            '"' if depth == 0 => quote = !quote,
            _ if quote => word.push(if c.is_whitespace() || c == '=' { '\u{1}' } else { c }),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            ';' | ' ' | '\t' | '\r' | '\n' => {
                if !word.is_empty() {
                    entry.push(std::mem::take(&mut word));
                }
                if c == ';' {
                    all.push(std::mem::take(&mut entry));
                }
            }
            _ => word.push(c),
        }
    }
    if !word.is_empty() {
        entry.push(word);
    }
    all.push(entry);
    all
}

/// Whether the own mail server says that the mail really comes from the
/// domain in „From“. Anybody can write such a header into a mail, so only
/// the topmost one counts, and only with the name of the own server: that
/// one puts its own above everything that came with the mail.
fn genuine(results: &[String], authserv: &str, from: &str) -> Result<(), String> {
    let Some(first) = results.first() else { return Err("Der Mailserver hat kein Ergebnis seiner Prüfung dazugeschrieben (Authentication-Results).".into()) };
    let entries = words(first);
    let name = entries.first().and_then(|e| e.first()).cloned().unwrap_or_default();
    if authserv.is_empty() {
        return Err(format!("In PINBOARD_MAIL_AUTHSERV steht nicht, welchem Mailserver zu glauben ist. Diese Mail nennt „{name}“."));
    }
    if !name.eq_ignore_ascii_case(authserv) {
        return Err(format!("Geprüft hat „{name}“, in PINBOARD_MAIL_AUTHSERV steht „{authserv}“."));
    }
    let domain = from.rsplit_once('@').map(|(_, d)| d.to_lowercase()).filter(|d| !d.is_empty()).ok_or("Der Absender hat keine Adresse.")?;
    let value = |entry: &[String], key: &str| entry.iter().skip(1).find_map(|w| w.split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.trim_start_matches('@').to_lowercase()));
    let method = |entry: &[String]| entry.first().and_then(|w| w.split_once('=')).map(|(m, r)| (m.split('/').next().unwrap_or_default().to_lowercase(), r.to_lowercase()));
    let mut dmarc = None;
    let mut dkim = false;
    for entry in &entries[1..] {
        match method(entry) {
            Some((m, r)) if m == "dmarc" => {
                let same = value(entry, "header.from").is_none_or(|d| d.rsplit('@').next() == Some(domain.as_str()));
                dmarc = Some(dmarc.unwrap_or(true) && r == "pass" && same);
            }
            Some((m, r)) if m == "dkim" && r == "pass" => {
                let by = value(entry, "header.d").or(value(entry, "header.i")).unwrap_or_default();
                let by = by.rsplit('@').next().unwrap_or_default();
                dkim |= by.contains('.') && (domain == by || domain.ends_with(&format!(".{by}")));
            }
            _ => {}
        }
    }
    match dmarc {
        Some(true) => Ok(()),
        // Without a rule of the domain the signature decides.
        None if dkim => Ok(()),
        _ => Err(format!("Der Mailserver konnte nicht bestätigen, dass sie von {domain} kommt.")),
    }
}

// ---- HTML

/// Plain words with the little Markdown that matters. Nothing is loaded
/// from elsewhere: pictures of the web are left out.
pub fn from_html(html: &str) -> String {
    let mut out = String::new();
    let (mut rest, mut links): (&str, Vec<(usize, String)>) = (html, Vec::new());
    let paragraph = |out: &mut String, lines: usize| {
        let kept = out.trim_end_matches([' ', '\n']).len();
        let there = out[kept..].matches('\n').count();
        out.truncate(kept);
        if kept > 0 {
            out.push_str(&"\n".repeat(there.max(lines).min(2)));
        }
    };
    while !rest.is_empty() {
        let (before, tag_on) = rest.split_once('<').unwrap_or((rest, ""));
        let words = entities(before);
        for c in words.chars() {
            if c.is_whitespace() && c != '\u{a0}' {
                if !out.ends_with([' ', '\n']) && !out.is_empty() {
                    out.push(' ');
                }
            } else {
                out.push(if c == '\u{a0}' { ' ' } else { c });
            }
        }
        if before.len() == rest.len() {
            break;
        }
        if let Some(comment) = tag_on.strip_prefix("!--") {
            rest = comment.split_once("-->").map_or("", |(_, r)| r);
            continue;
        }
        let (tag, after) = end_of_tag(tag_on);
        rest = after;
        let name: String = tag.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
        let close = tag.starts_with('/');
        match name.as_str() {
            "script" | "style" | "head" | "title" if !close => {
                let end = format!("</{name}");
                let low = rest.to_ascii_lowercase();
                rest = low.find(&end).map_or("", |i| &rest[i..]);
            }
            "br" => {
                out.truncate(out.trim_end_matches(' ').len());
                out.push('\n');
            }
            "p" | "table" | "ul" | "ol" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                paragraph(&mut out, 2);
                if !close && name.starts_with('h') {
                    out.push_str("### ");
                }
            }
            "div" | "tr" | "li" | "hr" => {
                paragraph(&mut out, 1);
                if !close && name == "li" {
                    out.push_str("- ");
                }
            }
            "b" | "strong" => mark(&mut out, close, "**"),
            "a" if !close => links.push((out.len(), attribute(tag, "href").filter(|h| h.starts_with("https://") || h.starts_with("http://") || h.starts_with("mailto:")).unwrap_or_default())),
            "a" => {
                if let Some((at, href)) = links.pop() {
                    let label = out.get(at..).unwrap_or_default().trim().replace(['[', ']', '\n'], " ");
                    if !href.is_empty() && !label.is_empty() && !href.contains([' ', '(', ')', '<', '>']) && at <= out.len() {
                        out.truncate(at);
                        if label == href || href.strip_prefix("mailto:") == Some(&label) { out.push_str(&label) } else { out.push_str(&format!("[{label}]({href})")) }
                    }
                }
            }
            _ => {}
        }
    }
    out.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").replace("****", "").trim().to_owned()
}

/// Stars only count next to a word.
fn mark(out: &mut String, close: bool, sign: &str) {
    if close {
        let kept = out.trim_end().len();
        let space = out.split_off(kept);
        out.push_str(sign);
        out.push_str(&space);
    } else {
        out.push_str(sign);
    }
}

fn end_of_tag(text: &str) -> (&str, &str) {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (None, '>') => return (&text[..i], &text[i + 1..]),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    (text, "")
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let at = low.find(&format!("{name}="))? + name.len() + 1;
    let value = &tag[at..];
    let value = match value.chars().next()? {
        q @ ('"' | '\'') => value[1..].split(q).next()?,
        _ => value.split_whitespace().next()?,
    };
    Some(entities(value).trim().to_owned())
}

fn entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        let found = after.char_indices().take(12).find(|(_, c)| *c == ';').and_then(|(end, _)| {
            let name = &after[..end];
            let c = match name {
                "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => '\u{a0}',
                "auml" => 'ä', "ouml" => 'ö', "uuml" => 'ü', "Auml" => 'Ä', "Ouml" => 'Ö', "Uuml" => 'Ü', "szlig" => 'ß',
                "euro" => '€', "ndash" => '–', "mdash" => '—', "hellip" => '…', "bdquo" => '„', "ldquo" => '“', "rdquo" => '”', "lsquo" => '‘', "rsquo" => '’', "sbquo" => '‚',
                "laquo" => '«', "raquo" => '»', "bull" => '•', "middot" => '·', "copy" => '©', "reg" => '®', "deg" => '°', "times" => '×', "eacute" => 'é', "egrave" => 'è', "agrave" => 'à', "zwnj" => '\u{200c}', "shy" => '\u{ad}',
                _ => {
                    let n = name.strip_prefix('#')?;
                    char::from_u32(match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => n.parse().ok()? })?
                }
            };
            Some((c, end))
        });
        match found {
            Some((c, end)) => {
                if !matches!(c, '\u{200c}' | '\u{ad}' | '\0') {
                    out.push(c);
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::{from_html, genuine, mail};

    fn ok(header: &str, from: &str) -> bool {
        genuine(&[header.to_owned()], "mx.example.org", from).is_ok()
    }

    #[test]
    fn only_the_own_server_can_vouch() {
        assert!(ok("mx.example.org; dmarc=pass (p=reject) header.from=verein.de", "anna@verein.de"));
        assert!(ok("mx.example.org 1;\r\n\tspf=fail; dkim=pass header.d=verein.de header.s=x", "anna@mail.verein.de"));
        assert!(ok("mx.example.org; dkim=pass header.i=@verein.de", "anna@verein.de"));
        // Another server, no result, a failed check, or somebody else's domain.
        assert!(!ok("mx.other.org; dmarc=pass header.from=verein.de", "anna@verein.de"));
        assert!(!ok("mx.example.org; none", "anna@verein.de"));
        assert!(!ok("mx.example.org; dmarc=fail header.from=verein.de; dkim=pass header.d=verein.de", "anna@verein.de"));
        assert!(!ok("mx.example.org; dmarc=pass header.from=evil.com", "anna@verein.de"));
        assert!(!ok("mx.example.org; dkim=pass header.d=evil.com", "anna@verein.de"));
        assert!(!ok("mx.example.org; dkim=pass header.d=ein.de", "anna@verein.de"));
        assert!(!ok("mx.example.org; spf=pass smtp.mailfrom=anna@verein.de", "anna@verein.de"));
        // What a sender can put into a value or a comment proves nothing.
        assert!(!ok("mx.example.org; spf=pass smtp.mailfrom=\"x; dmarc=pass header.from=verein.de\"", "anna@verein.de"));
        assert!(!ok("mx.example.org; spf=pass (x; dmarc=pass header.from=verein.de) smtp.mailfrom=a@evil.com", "anna@verein.de"));
        assert!(!ok("mx.example.org; spf=pass reason=\"\\\"; dmarc=pass header.from=verein.de\"", "anna@verein.de"));
        // Only the topmost one, and nobody without a name to believe.
        assert!(genuine(&["mx.example.org; dmarc=fail".into(), "mx.example.org; dmarc=pass".into()], "mx.example.org", "a@b.de").is_err());
        assert!(genuine(&["; dmarc=pass header.from=b.de".into()], "", "a@b.de").is_err());
        assert!(genuine(&[], "mx.example.org", "a@b.de").is_err());
    }

    #[test]
    fn html_becomes_words() {
        let html = "<html><head><title>x</title><style>p{}</style></head><body><p>Hallo&nbsp;Anna,</p><p>hier das <b>Angebot </b>f&uuml;r <a href=\"https://example.org/a?b=1&amp;c=2\">das Zelt</a>.<br>Gru&szlig;</p><ul><li>eins</li><li>zwei</li></ul><img src=\"https://spion.example/x.gif\"><script>alert(1)</script></body></html>";
        assert_eq!(from_html(html), "Hallo Anna,\n\nhier das **Angebot** für [das Zelt](https://example.org/a?b=1&c=2).\nGruß\n\n- eins\n- zwei");
        assert_eq!(from_html("a < b <a href='javascript:x()'>hier</a> &unbekannt; &"), "a hier &unbekannt; &");
        from_html("<a><a href=\"https://ä\">ü<p></a></a><b");
    }

    #[test]
    fn a_mail_is_taken_apart() {
        let raw = b"Return-Path: <anna@verein.de>\r\nDelivered-To: pinboard+abc@example.org\r\nAuthentication-Results: mx.example.org; dmarc=pass header.from=verein.de\r\nFrom: =?utf-8?q?Anna_M=C3=BCller?= <Anna@Verein.de>\r\nTo: Team <team@verein.de>\r\nSubject: =?utf-8?b?WmVsdCBmw7xycyBGZXN0?=\r\nMessage-ID: <2@verein.de>\r\nIn-Reply-To: <1@verein.de>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/plain; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nGr=FC=DFe\r\n--x\r\nContent-Type: application/pdf; name=\"Angebot.pdf\"\r\nContent-Disposition: attachment; filename=\"Angebot.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\nSGFsbG8=\r\n--x--\r\n";
        let Some(m) = mail(raw, "mx.example.org") else { panic!("no mail") };
        assert_eq!((m.from.as_str(), m.from_name.as_str(), m.subject.as_str(), m.text.as_str()), ("anna@verein.de", "Anna Müller", "Zelt fürs Fest", "Grüße"));
        assert!(m.verified.is_ok() && !m.automatic);
        assert!(m.to.contains(&"pinboard+abc@example.org".to_owned()));
        assert_eq!(m.answers, ["1@verein.de"]);
        assert_eq!(m.files, [("Angebot.pdf".to_owned(), b"Hallo".to_vec())]);
    }
}
