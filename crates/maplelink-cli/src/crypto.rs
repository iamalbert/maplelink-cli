//! Cryptographic primitives and GGM ticket decoding for MapleLink CLI.

use des::cipher::{BlockCipherDecrypt, KeyInit};
use des::Des;

/// Decode a hex string into bytes; `None` on odd length or a non-hex digit.
fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Decrypt a hex-encoded DES ECB ciphertext using an 8-byte ASCII key.
pub fn des_ecb_decrypt_hex(hex_ciphertext: &str, key_ascii: &str) -> Option<String> {
    if key_ascii.len() != 8 {
        return None;
    }

    let key_bytes: [u8; 8] = key_ascii.as_bytes().try_into().ok()?;
    let cipher = Des::new_from_slice(&key_bytes).ok()?;

    let ciphertext = decode_hex(hex_ciphertext)?;
    if ciphertext.len() % 8 != 0 {
        return None;
    }

    let mut plaintext = ciphertext;
    for chunk in plaintext.as_chunks_mut::<8>().0 {
        let block: &mut des::cipher::Array<u8, _> = chunk.as_mut_slice().try_into().unwrap();
        cipher.decrypt_block(block);
    }

    // Trim null bytes and convert to ASCII string
    let trimmed: Vec<u8> = plaintext.into_iter().take_while(|&b| b != 0).collect();
    String::from_utf8(trimmed).ok()
}

/// The substitution tables the game manager's payload decoder uses.
const TICKET_TABLES: [&str; 8] = [
    "bac987d65e432f10",
    "3bc4d5e6f2a79108",
    "cdbeaf9012456378",
    "4e6fb81a3c5d7092",
    "bdef1246789ac530",
    "5f82cb4093e71d6a",
    "df1468ace0357b92",
    "b50c61a4f93e82d7",
];

#[derive(Debug, Clone)]
pub struct LaunchTicket {
    pub launch_ticket: String,
    #[allow(dead_code)]
    pub service_account: String,
}

/// Decode the GGM launch ticket from the game start page.
pub fn decode_launch_ticket(data: &str) -> Option<LaunchTicket> {
    let selector = usize::from_str_radix(data.get(..1)?, 16).ok()?;
    let body = data.get(1..)?;

    let mut order: Vec<usize> = vec![selector % 4, selector % TICKET_TABLES.len()];
    order.extend(0..TICKET_TABLES.len());
    order.dedup();

    for index in order {
        if let Some(ticket) = decode_with_table(body, selector, TICKET_TABLES[index]) {
            return Some(ticket);
        }
    }
    None
}

fn decode_with_table(body: &str, selector: usize, table: &str) -> Option<LaunchTicket> {
    let mut normalized = String::with_capacity(body.len());
    for c in body.chars() {
        normalized.push(std::char::from_digit(table.find(c)? as u32, 16)?);
    }

    let key_at = selector + 1;
    let key = normalized.get(key_at..key_at + 8)?;
    let ciphertext = format!(
        "{}{}",
        normalized.get(..key_at)?,
        normalized.get(key_at + 8..)?
    );

    let plaintext = des_ecb_decrypt_hex(&ciphertext, key)?;
    let field = |name: &str| -> Option<String> {
        plaintext
            .split(['&', ';'])
            .find_map(|kv| kv.trim().strip_prefix(&format!("{name}=")))
            .map(str::to_string)
    };

    Some(LaunchTicket {
        launch_ticket: field("LaunchTicket")?,
        service_account: field("ServiceAccount").unwrap_or_default(),
    })
}

/// Turn an encrypted credential payload into game credentials.
/// The first 8 characters are the DES key for the rest.
pub fn decrypt_otp_payload(payload: &str) -> Result<String, String> {
    if payload.len() < 8 {
        return Err("OTP payload too short for DES key".into());
    }
    let key = &payload[..8];
    let ciphertext = &payload[8..];
    des_ecb_decrypt_hex(ciphertext, key).ok_or_else(|| "DES decryption failed".into())
}

#[derive(Debug, Clone)]
pub struct ClientIntegrity {
    pub cv: String,
    pub hash: String,
    pub arch: String,
}

const GGM_FALLBACK_CV: &str = "1.5.0.2";
const GGM_FALLBACK_HASH: &str = "dfd568a69d87abcd8f4a93d1a4481ebb57712d1d28ab0b6fc018fcf140101e06";

const HOTFIX_URLS: &[&str] = &[
    "https://raw.githubusercontent.com/lshw54/maplelink/main/ggm-client.json",
    "https://cdn.jsdelivr.net/gh/lshw54/maplelink@main/ggm-client.json",
    "https://fastly.jsdelivr.net/gh/lshw54/maplelink@main/ggm-client.json",
];

/// Fetch latest client integrity values with built-in fallback.
pub async fn get_client_integrity(client: &reqwest::Client) -> ClientIntegrity {
    let arch = if cfg!(target_pointer_width = "64") {
        "x64".to_string()
    } else {
        "x86".to_string()
    };

    for url in HOTFIX_URLS {
        if let Ok(resp) = client
            .get(*url)
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
        {
            if let Ok(text) = resp.text().await {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let (Some(cv), Some(hash)) = (val["cv"].as_str(), val["hash"].as_str()) {
                        let cv = cv.trim().to_string();
                        let hash = hash.trim().to_ascii_lowercase();
                        if !cv.is_empty() && hash.len() == 64 {
                            return ClientIntegrity { cv, hash, arch };
                        }
                    }
                }
            }
        }
    }

    ClientIntegrity {
        cv: GGM_FALLBACK_CV.to_string(),
        hash: GGM_FALLBACK_HASH.to_string(),
        arch,
    }
}
