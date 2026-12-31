//! Encrypts passwords for other services. The key lies next to the
//! database in a file of its own: a copy of the database alone is no use.

use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

use crate::error::{CoreError, Result};
use crate::util;

pub struct Vault(XChaCha20Poly1305);

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(bytes)
}

impl Vault {
    pub fn random() -> Result<Self> {
        Ok(Self(XChaCha20Poly1305::new(&random::<32>()?.into())))
    }

    /// Reads the key, or makes one at the first start.
    pub fn open(file: &Path) -> Result<Self> {
        let fail = |e: std::io::Error| CoreError::Internal(format!("{}: {e}", file.display()));
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let text = util::random_secret()?;
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
                std::io::Write::write_all(&mut options.open(file).map_err(fail)?, text.as_bytes()).map_err(fail)?;
                text
            }
            Err(e) => return Err(fail(e)),
        };
        let text = text.trim();
        let mut key = [0u8; 32];
        let valid = text.len() == 64 && text.is_ascii() && key.iter_mut().enumerate().all(|(i, b)| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map(|v| *b = v).is_ok());
        if !valid {
            return Err(CoreError::Internal(format!("{} is not a key of 64 hex digits", file.display())));
        }
        Ok(Self(XChaCha20Poly1305::new(&key.into())))
    }

    pub fn close(&self, secret: &str) -> Result<String> {
        let nonce = random::<24>()?;
        let sealed = self.0.encrypt(XNonce::from_slice(&nonce), secret.as_bytes()).map_err(|e| CoreError::Internal(e.to_string()))?;
        Ok(STANDARD.encode([nonce.as_slice(), &sealed].concat()))
    }

    /// None if the key is another one or somebody has touched the text.
    pub fn read(&self, sealed: &str) -> Option<String> {
        let bytes = STANDARD.decode(sealed).ok()?;
        let (nonce, rest) = bytes.split_at_checked(24)?;
        String::from_utf8(self.0.decrypt(XNonce::from_slice(nonce), rest).ok()?).ok()
    }
}
