//! As much IMAP (RFC 3501, RFC 6851) as it takes to empty a mailbox.

use std::io::{BufRead, BufReader, Error, Read, Result, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::{Mailbox, Security};

const WAIT: Duration = Duration::from_secs(30);
/// No line of an honest server is longer.
const MAX_LINE: u64 = 1024 * 1024;

trait Line: Read + Write + Send {}
impl<T: Read + Write + Send> Line for T {}

pub struct Session {
    stream: BufReader<Box<dyn Line>>,
    tag: u32,
    /// What is put before the name of a folder, and the sign between two
    prefix: String,
    can_move: bool,
}

/// One answer: its text, and the literals in it in their order.
#[derive(Default)]
struct Answer {
    text: String,
    literals: Vec<Vec<u8>>,
}

fn odd(text: impl Into<String>) -> Error {
    Error::other(text.into())
}

fn tls(tcp: TcpStream, host: &str) -> Result<Box<dyn Line>> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(Error::other)?;
    let mut connection = ClientConnection::new(Arc::new(config), name).map_err(Error::other)?;
    let mut tcp = tcp;
    while connection.is_handshaking() {
        connection.complete_io(&mut tcp).map_err(|e| odd(format!("Die verschlüsselte Verbindung zum Postfach kommt nicht zustande: {e}")))?;
    }
    Ok(Box::new(StreamOwned::new(connection, tcp)))
}

fn line(from: &mut impl BufRead) -> Result<String> {
    let mut bytes = Vec::new();
    from.take(MAX_LINE).read_until(b'\n', &mut bytes)?;
    if !bytes.ends_with(b"\n") {
        return Err(odd("Das Postfach hat die Verbindung beendet."));
    }
    Ok(String::from_utf8_lossy(&bytes).trim_end_matches(['\r', '\n']).to_owned())
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Session {
    pub fn open(set: &Mailbox) -> Result<Self> {
        let unreachable = |e: Error| odd(format!("Das Postfach {} ist nicht erreichbar: {e}", set.host));
        let mut last = odd("Die Adresse gibt es nicht.");
        let mut tcp = None;
        for address in (set.host.as_str(), set.port).to_socket_addrs().map_err(unreachable)? {
            match TcpStream::connect_timeout(&address, Duration::from_secs(10)) {
                Ok(t) => {
                    tcp = Some(t);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let Some(mut tcp) = tcp else { return Err(unreachable(last)) };
        tcp.set_read_timeout(Some(WAIT))?;
        tcp.set_write_timeout(Some(WAIT))?;
        let plain: Box<dyn Line> = match set.security {
            Security::Tls => tls(tcp, &set.host)?,
            Security::None => Box::new(tcp),
            Security::Starttls => {
                // Byte by byte: whatever comes after the answer and before
                // the encryption was not sent by the server.
                let mut one = |until: &str| -> Result<String> {
                    let mut text = Vec::new();
                    loop {
                        let mut b = [0u8];
                        tcp.read_exact(&mut b)?;
                        text.push(b[0]);
                        if text.len() > 8192 {
                            return Err(odd("Das Postfach antwortet unverständlich."));
                        }
                        if b[0] == b'\n' {
                            let l = String::from_utf8_lossy(&text).trim().to_owned();
                            if l.starts_with(until) {
                                return Ok(l);
                            }
                            text.clear();
                        }
                    }
                };
                one("* ")?;
                // The greeting is read; from here the same stream is written.
                tcp.write_all(b"s1 STARTTLS\r\n")?;
                let mut text = Vec::new();
                let mut b = [0u8];
                loop {
                    tcp.read_exact(&mut b)?;
                    text.push(b[0]);
                    if b[0] == b'\n' {
                        if text.starts_with(b"s1 ") {
                            break;
                        }
                        text.clear();
                    }
                    if text.len() > 8192 {
                        return Err(odd("Das Postfach antwortet unverständlich."));
                    }
                }
                if !text.to_ascii_uppercase().starts_with(b"S1 OK") {
                    return Err(odd("Das Postfach kann kein STARTTLS."));
                }
                tls(tcp, &set.host)?
            }
        };
        let mut s = Self { stream: BufReader::new(plain), tag: 0, prefix: String::new(), can_move: false };
        if set.security != Security::Starttls {
            let hello = line(&mut s.stream)?;
            if !hello.starts_with("* OK") && !hello.starts_with("* PREAUTH") {
                return Err(odd("Das Postfach nimmt gerade niemanden an."));
            }
        }
        s.login(&set.user, &set.password)?;
        let can = s.run("CAPABILITY")?;
        s.can_move = can.iter().any(|a| a.text.to_uppercase().split(' ').any(|w| w == "MOVE"));
        Ok(s)
    }

    fn send(&mut self, text: &[u8]) -> Result<()> {
        let out = self.stream.get_mut();
        out.write_all(text)?;
        out.flush()
    }

    fn login(&mut self, user: &str, password: &str) -> Result<()> {
        let plain = |t: &str| t.chars().all(|c| (' '..='~').contains(&c));
        let refused = |_| odd("Das Postfach nimmt Name und Passwort nicht an.");
        if plain(user) && plain(password) {
            self.run(&format!("LOGIN {} {}", quoted(user), quoted(password))).map(|_| ()).map_err(refused)
        } else {
            // Anything beyond ASCII has to go as a literal.
            self.tag += 1;
            let tag = format!("a{}", self.tag);
            self.send(format!("{tag} LOGIN {{{}}}\r\n", user.len()).as_bytes())?;
            self.go_on()?;
            self.send(format!("{user} {{{}}}\r\n", password.len()).as_bytes())?;
            self.go_on()?;
            self.send(format!("{password}\r\n").as_bytes())?;
            self.answers(&tag).map(|_| ()).map_err(refused)
        }
    }

    fn go_on(&mut self) -> Result<()> {
        loop {
            let l = line(&mut self.stream)?;
            if l.starts_with('+') {
                return Ok(());
            }
            if !l.starts_with("* ") {
                return Err(odd("Das Postfach antwortet unverständlich."));
            }
        }
    }

    fn run(&mut self, command: &str) -> Result<Vec<Answer>> {
        self.tag += 1;
        let tag = format!("a{}", self.tag);
        self.send(format!("{tag} {command}\r\n").as_bytes())?;
        self.answers(&tag)
    }

    fn answers(&mut self, tag: &str) -> Result<Vec<Answer>> {
        let mut all = Vec::new();
        loop {
            let mut a = Answer::default();
            loop {
                let l = line(&mut self.stream)?;
                let size = l.strip_suffix('}').and_then(|l| l.rsplit_once('{')).and_then(|(_, n)| n.trim_end_matches('+').parse::<u64>().ok());
                a.text += &l;
                let Some(size) = size else { break };
                if size > crate::MAX_MAIL + 1024 * 1024 {
                    return Err(odd("Das Postfach schickt mehr als gefragt."));
                }
                let mut bytes = Vec::new();
                self.stream.by_ref().take(size).read_to_end(&mut bytes)?;
                if bytes.len() as u64 != size {
                    return Err(odd("Das Postfach hat die Verbindung beendet."));
                }
                a.literals.push(bytes);
            }
            if let Some(rest) = a.text.strip_prefix(tag).and_then(|r| r.strip_prefix(' ')) {
                return if rest.to_uppercase().starts_with("OK") { Ok(all) } else { Err(odd(format!("Das Postfach meldet: {}", rest.chars().take(200).collect::<String>()))) };
            }
            all.push(a);
        }
    }

    /// Opens a folder and gives its UIDVALIDITY.
    pub fn select(&mut self, folder: &str) -> Result<u64> {
        let all = self.run(&format!("SELECT {}", quoted(folder)))?;
        Ok(all.iter().find_map(|a| a.text.split_once("[UIDVALIDITY ")?.1.split(']').next()?.trim().parse().ok()).unwrap_or(0))
    }

    /// Everything that lies there, the oldest first.
    pub fn uids(&mut self) -> Result<Vec<u64>> {
        let all = self.run("UID SEARCH UNDELETED")?;
        let mut uids: Vec<u64> = all.iter().filter_map(|a| a.text.strip_prefix("* SEARCH")).flat_map(|t| t.split_whitespace().filter_map(|n| n.parse().ok())).collect();
        uids.sort_unstable();
        Ok(uids)
    }

    pub fn size(&mut self, uid: u64) -> Result<u64> {
        let all = self.run(&format!("UID FETCH {uid} (RFC822.SIZE)"))?;
        Ok(all.iter().find_map(|a| a.text.split_once("RFC822.SIZE ")?.1.split([' ', ')']).next()?.parse().ok()).unwrap_or(0))
    }

    /// The mail, or only its head. None: it has gone in the meantime.
    pub fn fetch(&mut self, uid: u64, head: bool) -> Result<Option<Vec<u8>>> {
        let all = self.run(&format!("UID FETCH {uid} (BODY.PEEK[{}])", if head { "HEADER" } else { "" }))?;
        Ok(all.into_iter().filter(|a| a.text.contains("FETCH")).find_map(|mut a| if a.literals.is_empty() { None } else { Some(a.literals.swap_remove(0)) }))
    }

    /// Makes sure that the folders are there. On some servers all of them
    /// lie below the inbox.
    pub fn folders(&mut self, names: &[&str]) -> Result<()> {
        let there = self.run("LIST \"\" \"*\"")?;
        let listed = |name: &str| there.iter().any(|a| a.text.ends_with(&format!(" {name}")) || a.text.ends_with(&quoted(name)) || a.literals.iter().any(|l| l == name.as_bytes()));
        let sign = there.iter().find_map(|a| a.text.split('"').nth(1).filter(|s| s.len() == 1)).unwrap_or("/").to_owned();
        let below = format!("INBOX{sign}");
        if names.iter().all(|n| listed(n)) {
            return Ok(());
        }
        if names.iter().all(|n| listed(&format!("{below}{n}"))) {
            self.prefix = below;
            return Ok(());
        }
        for name in names {
            if listed(&format!("{}{name}", self.prefix)) {
                continue;
            }
            let made = self.run(&format!("CREATE {}", quoted(&format!("{}{name}", self.prefix))));
            if made.is_err() {
                if !self.prefix.is_empty() {
                    return made.map(|_| ());
                }
                self.prefix.clone_from(&below);
                self.run(&format!("CREATE {}", quoted(&format!("{below}{name}"))))?;
            }
        }
        Ok(())
    }

    pub fn put_away(&mut self, uid: u64, folder: &str) -> Result<()> {
        let to = quoted(&format!("{}{folder}", self.prefix));
        if self.can_move {
            return self.run(&format!("UID MOVE {uid} {to}")).map(|_| ());
        }
        self.run(&format!("UID COPY {uid} {to}"))?;
        // Marked only: EXPUNGE would also take what others have marked.
        self.run(&format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)")).map(|_| ())
    }

    pub fn close(mut self) {
        let _ = self.run("LOGOUT");
    }
}
