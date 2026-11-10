//! Beanfun API client for MapleLink CLI.

use std::sync::Arc;
use std::time::Duration;
use chrono::Utc;
use regex::Regex;
use reqwest::cookie::{CookieStore, Jar};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, ACCEPT_ENCODING, ACCEPT_LANGUAGE, USER_AGENT};
use reqwest::Client;
use url::Url;

use crate::crypto::{decode_launch_ticket, decrypt_otp_payload, get_client_integrity};
use crate::session::{CliGameAccount, CliSession};

const DEFAULT_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36";
const SEC_CH_UA: &str =
    "\"Not(A:Brand\";v=\"99\", \"Google Chrome\";v=\"133\", \"Chromium\";v=\"133\"";

const TW_HOST: &str = "tw.beanfun.com";
const DEFAULT_SERVICE_CODE: &str = "610074";
const DEFAULT_SERVICE_REGION: &str = "T9";

pub struct BeanfunClient {
    pub client: Client,
    pub cookie_jar: Arc<Jar>,
}

#[derive(Debug, Clone)]
pub struct QrStartData {
    pub session_key: String,
    pub verification_token: String,
    pub deeplink: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum QrPollStatus {
    Pending,
    Confirmed,
    Expired,
}

impl Default for BeanfunClient {
    fn default() -> Self {
        Self::new()
    }
}

impl BeanfunClient {
    pub fn new() -> Self {
        let cookie_jar = Arc::new(Jar::default());

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(DEFAULT_UA));
        headers.insert(HeaderName::from_static("sec-ch-ua"), HeaderValue::from_static(SEC_CH_UA));
        headers.insert(HeaderName::from_static("sec-ch-ua-mobile"), HeaderValue::from_static("?0"));
        headers.insert(HeaderName::from_static("sec-ch-ua-platform"), HeaderValue::from_static("\"Windows\""));
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7"));
        headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));

        let client = Client::builder()
            .cookie_provider(cookie_jar.clone())
            .default_headers(headers)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to build HTTP client");

        Self { client, cookie_jar }
    }

    pub fn from_session(session: &CliSession) -> Self {
        let instance = Self::new();
        let tw_url: Url = "https://tw.beanfun.com/".parse().unwrap();
        let login_url: Url = "https://login.beanfun.com/".parse().unwrap();

        for cookie in &session.cookies {
            instance.cookie_jar.add_cookie_str(cookie, &tw_url);
            instance.cookie_jar.add_cookie_str(cookie, &login_url);
        }
        instance
    }

    pub fn export_cookies(&self) -> Vec<String> {
        let mut result = Vec::new();
        let tw_url: Url = "https://tw.beanfun.com/".parse().unwrap();
        let login_url: Url = "https://login.beanfun.com/".parse().unwrap();

        if let Some(c) = self.cookie_jar.cookies(&tw_url) {
            if let Ok(s) = c.to_str() {
                for part in s.split(';') {
                    let trimmed = part.trim();
                    if !trimmed.is_empty() {
                        result.push(trimmed.to_string());
                    }
                }
            }
        }
        if let Some(c) = self.cookie_jar.cookies(&login_url) {
            if let Ok(s) = c.to_str() {
                for part in s.split(';') {
                    let trimmed = part.trim();
                    if !trimmed.is_empty() && !result.contains(&trimmed.to_string()) {
                        result.push(trimmed.to_string());
                    }
                }
            }
        }
        result
    }

    /// Step 1: Initialize QR login flow and retrieve DeepLink.
    pub async fn start_qr_login(&self) -> Result<QrStartData, String> {
        let skey = self.get_session_key().await?;
        let api_base = "https://login.beanfun.com";
        let index_url = format!("{api_base}/Login/Index?pSKey={skey}");

        let index_html = self
            .client
            .get(&index_url)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch login index page: {e}"))?
            .text()
            .await
            .unwrap_or_default();

        let token_re = Regex::new(
            r#"<input[^>]+name=["']__RequestVerificationToken["'][^>]+value=["']([^"']+)["']"#,
        )
        .map_err(|e| e.to_string())?;

        let verification_token = token_re
            .captures(&index_html)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();

        let init_url = format!("{api_base}/Login/InitLogin?pSKey={skey}");
        let init_resp = self
            .client
            .get(&init_url)
            .header("Referer", &index_url)
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Origin", api_base)
            .send()
            .await
            .map_err(|e| format!("Failed to request InitLogin: {e}"))?;

        let init_text = init_resp.text().await.unwrap_or_default();
        let init_json: serde_json::Value = serde_json::from_str(&init_text)
            .map_err(|e| format!("Invalid InitLogin response format: {e}"))?;

        if init_json["Result"].as_i64() != Some(0) {
            return Err("Beanfun InitLogin returned non-zero error".into());
        }

        let deeplink = init_json["ResultData"]["DeepLink"]
            .as_str()
            .or_else(|| init_json["ResultData"]["strUrl"].as_str())
            .unwrap_or_default()
            .to_string();

        if deeplink.is_empty() {
            return Err("No DeepLink found in Beanfun response".into());
        }

        Ok(QrStartData {
            session_key: skey,
            verification_token,
            deeplink,
        })
    }

    async fn get_session_key(&self) -> Result<String, String> {
        let url = "https://tw.beanfun.com/beanfun_block/bflogin/default.aspx?service=999999_T0";

        let noredirect = Client::builder()
            .cookie_provider(self.cookie_jar.clone())
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;

        let resp = noredirect
            .get(url)
            .header("User-Agent", DEFAULT_UA)
            .send()
            .await
            .map_err(|e| format!("Failed to initiate session-key request: {e}"))?;

        let location = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|h| h.to_str().ok())
            .unwrap_or_default()
            .to_string();

        let final_url = resp.url().to_string();

        let target = if location.is_empty() { &final_url } else { &location };
        let re = Regex::new(r"[pP]?[sS][Kk]ey=([^&\s]+)").unwrap();
        re.captures(target)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
            .ok_or_else(|| {
                if target.contains("BlockIPMessage") {
                    "Beanfun temporarily blocked this IP — please wait a few minutes and retry".into()
                } else {
                    format!("Failed to extract session key from redirect URL: {target}")
                }
            })
    }

    /// Step 2: Poll QR code status.
    pub async fn poll_qr_status(
        &self,
        session_key: &str,
        verification_token: &str,
    ) -> Result<QrPollStatus, String> {
        let url = "https://login.beanfun.com/QRLogin/CheckLoginStatus";

        let resp = self
            .client
            .post(url)
            .header(
                "Referer",
                format!("https://login.beanfun.com/Login/Index?pSKey={session_key}"),
            )
            .header("Origin", "https://login.beanfun.com")
            .header("RequestVerificationToken", verification_token)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Content-Length", "0")
            .body("")
            .send()
            .await
            .map_err(|e| format!("QR poll request failed: {e}"))?;

        let text = resp.text().await.unwrap_or_default();
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("Failed to parse poll response: {e}"))?;

        let result_msg = json["ResultMessage"].as_str().unwrap_or("");

        match result_msg {
            "Failed" | "Wait Login" => Ok(QrPollStatus::Pending),
            "Token Expired" => Ok(QrPollStatus::Expired),
            "Success" => Ok(QrPollStatus::Confirmed),
            _ => Ok(QrPollStatus::Pending),
        }
    }

    /// Step 3: Complete QR login and retrieve session.
    pub async fn complete_qr_login(&self, session_key: &str) -> Result<CliSession, String> {
        let api_base = "https://login.beanfun.com";

        // GET QRLogin endpoint
        let qr_login_url = format!("{api_base}/QRLogin/QRLogin");
        let _ = self
            .client
            .get(&qr_login_url)
            .header("Referer", format!("{api_base}/Login/Index?pSKey={session_key}"))
            .send()
            .await;

        // GET SendLogin page
        let send_login_url = format!("{api_base}/Login/SendLogin");
        let send_login_html = self
            .client
            .get(&send_login_url)
            .header("Referer", format!("{api_base}/Login/Index?pSKey={session_key}"))
            .send()
            .await
            .map_err(|e| format!("Failed to request SendLogin: {e}"))?
            .text()
            .await
            .unwrap_or_default();

        // Extract hidden form fields
        let input_re = Regex::new(r#"<input[^>]+>"#).unwrap();
        let name_re = Regex::new(r#"name\s*=\s*['"]([^'"]+)['"]"#).unwrap();
        let value_re = Regex::new(r#"value\s*=\s*['"]([^'"]*)['"]"#).unwrap();

        let mut form_fields: Vec<(String, String)> = Vec::new();
        for cap in input_re.captures_iter(&send_login_html) {
            let tag = cap.get(0).map_or("", |m| m.as_str());
            if tag.contains("type=\"submit\"") || tag.contains("type='submit'") {
                continue;
            }
            if let (Some(n), Some(v)) = (name_re.captures(tag), value_re.captures(tag)) {
                let name = n.get(1).map_or("", |m| m.as_str()).to_string();
                let val = v.get(1).map_or("", |m| m.as_str()).to_string();
                if !name.is_empty() {
                    form_fields.push((name, val));
                }
            }
        }

        if form_fields.is_empty() {
            return Err("No form fields found in SendLogin page".into());
        }

        // POST to return.aspx without redirect
        let return_url = "https://tw.beanfun.com/beanfun_block/bflogin/return.aspx";
        let form_body = form_fields
            .iter()
            .map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&");

        let tw_url: Url = "https://tw.beanfun.com/".parse().unwrap();
        let login_url_parsed: Url = "https://login.beanfun.com/".parse().unwrap();

        let mut cookie_header = String::new();
        if let Some(c) = self.cookie_jar.cookies(&tw_url) {
            if let Ok(s) = c.to_str() {
                cookie_header.push_str(s);
            }
        }
        if let Some(c) = self.cookie_jar.cookies(&login_url_parsed) {
            if let Ok(s) = c.to_str() {
                if !cookie_header.is_empty() {
                    cookie_header.push_str("; ");
                }
                cookie_header.push_str(s);
            }
        }

        let no_redirect_client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?;

        let mut req = no_redirect_client
            .post(return_url)
            .header("User-Agent", DEFAULT_UA)
            .header("Referer", format!("{api_base}/"))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form_body);

        if !cookie_header.is_empty() {
            req = req.header("Cookie", &cookie_header);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("Failed to submit return.aspx: {e}"))?;

        let mut web_token = String::new();
        for val in resp.headers().get_all("set-cookie") {
            if let Ok(s) = val.to_str() {
                self.cookie_jar.add_cookie_str(s, &tw_url);
                if let Some(token) = s
                    .split(';')
                    .next()
                    .and_then(|p| p.trim().strip_prefix("bfWebToken="))
                {
                    web_token = token.to_string();
                }
            }
        }

        if web_token.is_empty() {
            let echo_url =
                "https://tw.beanfun.com/beanfun_block/generic_handlers/echo_token.ashx?webtoken=1";
            let echo_text = self
                .client
                .get(echo_url)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .text()
                .await
                .unwrap_or_default();

            if !echo_text.contains("ResultCode:1") {
                return Err("Beanfun login verification failed (no valid WebToken)".into());
            }
            web_token = "verified".to_string();
        }

        let cookies = self.export_cookies();
        let session = CliSession {
            token: web_token,
            expires_at: Utc::now() + chrono::Duration::hours(6),
            account_name: "TW User".to_string(),
            session_key: Some(session_key.to_string()),
            cookies,
            cached_accounts: Vec::new(),
        };

        Ok(session)
    }

    /// Retrieve game accounts for MapleStory.
    pub async fn get_game_accounts(&self) -> Result<Vec<CliGameAccount>, String> {
        let tw_url: Url = "https://tw.beanfun.com/".parse().unwrap();
        let web_token = self
            .cookie_jar
            .cookies(&tw_url)
            .and_then(|c| c.to_str().ok().map(|s| s.to_string()))
            .and_then(|cookies| {
                cookies.split(';').find_map(|p| {
                    let p = p.trim();
                    p.strip_prefix("bfWebToken=").map(str::to_string)
                })
            })
            .unwrap_or_default();

        let sc = DEFAULT_SERVICE_CODE;
        let sr = DEFAULT_SERVICE_REGION;

        if !web_token.is_empty() {
            let auth_url = format!(
                "https://{TW_HOST}/beanfun_block/auth.aspx?channel=game_zone\
                 &page_and_query=game_start.aspx%3Fservice_code_and_region%3D{sc}_{sr}\
                 &web_token={web_token}"
            );
            let _ = self.client.get(&auth_url).send().await;
        }

        let timestamp = chrono::Local::now().format("%Y%m%d%H%M%S%3f").to_string();
        let list_url = format!(
            "https://{TW_HOST}/beanfun_block/game_zone/game_server_account_list.aspx?sc={sc}&sr={sr}&dt={timestamp}"
        );

        let list_html = self
            .client
            .get(&list_url)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch account list: {e}"))?
            .text()
            .await
            .unwrap_or_default();

        let re = Regex::new(r#"onclick="([^"]*)"><div id="(\w+)" sn="(\d+)" name="([^"]+)""#)
            .map_err(|e| e.to_string())?;

        let mut accounts = Vec::new();
        for caps in re.captures_iter(&list_html) {
            let sid = caps.get(2).map_or("", |m| m.as_str()).to_string();
            let ssn = caps.get(3).map_or("", |m| m.as_str()).to_string();
            let raw_name = caps.get(4).map_or("", |m| m.as_str());
            let name = decode_html_entities(raw_name);

            if sid.is_empty() || ssn.is_empty() || name.is_empty() {
                continue;
            }

            let status = if caps.get(1).map_or("", |m| m.as_str()).is_empty() {
                "Banned".to_string()
            } else {
                "Normal".to_string()
            };

            accounts.push(CliGameAccount {
                id: sid,
                sn: ssn,
                display_name: name,
                status,
            });
        }

        accounts.sort_by(|a, b| a.sn.cmp(&b.sn));
        Ok(accounts)
    }

    /// Retrieve game credentials (OTP).
    pub async fn get_otp(&self, account: &CliGameAccount) -> Result<String, String> {
        let sc = DEFAULT_SERVICE_CODE;
        let sr = DEFAULT_SERVICE_REGION;
        let timestamp = get_current_time_method2();

        let step2_url = format!(
            "https://{TW_HOST}/beanfun_block/game_zone/game_start_step2.aspx\
             ?service_code={sc}&service_region={sr}&sotp={}&dt={timestamp}",
            account.sn
        );

        let html = self
            .client
            .get(&step2_url)
            .send()
            .await
            .map_err(|e| format!("Failed to request game start page: {e}"))?
            .text()
            .await
            .unwrap_or_default();

        let ticket = extract_ggm_ticket(&html)
            .ok_or_else(|| "Failed to extract GGM launch ticket from game start page".to_string())?;

        let launch = decode_launch_ticket(&ticket.data)
            .ok_or_else(|| "Failed to decode GGM launch ticket".to_string())?;

        let integrity = get_client_integrity(&self.client).await;
        let otp_url =
            format!("https://{TW_HOST}/beanfun_block/generic_handlers/get_webstart_otp_v2.ashx");

        let body = serde_json::json!({
            "SN": ticket.sn,
            "LaunchTicket": launch.launch_ticket,
            "CV": integrity.cv,
            "Hash": integrity.hash,
            "arch": integrity.arch,
        });

        let resp = self
            .client
            .post(&otp_url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Failed to request OTP from generic handler: {e}"))?;

        let text = resp.text().await.unwrap_or_default();
        let resp_json: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("Invalid JSON OTP response: {e}"))?;

        if resp_json["result"].as_i64() != Some(1) {
            let msg = resp_json["message"].as_str().unwrap_or("Unknown error");
            return Err(format!("Beanfun OTP request refused: {msg}"));
        }

        let payload = resp_json["data"]
            .as_str()
            .ok_or_else(|| "OTP response carried no data".to_string())?;

        decrypt_otp_payload(payload)
    }

    /// Check if current session token is still valid.
    pub async fn check_status(&self) -> Result<bool, String> {
        let url =
            format!("https://{TW_HOST}/beanfun_block/generic_handlers/echo_token.ashx?webtoken=1");

        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Echo token request failed: {e}"))?;

        let text = resp.text().await.unwrap_or_default();
        Ok(text.contains("ResultCode:1"))
    }

    /// Logout from Beanfun servers.
    pub async fn logout(&self) -> Result<(), String> {
        let _ = self
            .client
            .get(&format!(
                "https://{TW_HOST}/generic_handlers/remove_bflogin_session.ashx"
            ))
            .send()
            .await;

        let _ = self
            .client
            .get("https://tw.newlogin.beanfun.com/logout.aspx?service=999999_T0")
            .send()
            .await;

        Ok(())
    }
}

fn get_current_time_method2() -> String {
    let now = chrono::Local::now();
    let year = now.format("%Y");
    let month_zero_based = now.format("%m").to_string().parse::<u32>().unwrap_or(1) - 1;
    let rest = now.format("%d%H%M%S%3f");
    format!("{year}{month_zero_based}{rest}")
}

struct GgmTicket {
    sn: String,
    data: String,
}

fn extract_ggm_ticket(html: &str) -> Option<GgmTicket> {
    let field = |name: &str| -> Option<String> {
        let re = Regex::new(&format!(
            r#"(?s)m_objData\s*=\s*\{{.*?"{name}"\s*:\s*"([^"]*)""#
        ))
        .ok()?;
        Some(re.captures(html)?.get(1)?.as_str().to_string())
    };
    let sn = field("sn")?;
    let data = field("data")?;
    if sn.is_empty() || data.is_empty() {
        return None;
    }
    Some(GgmTicket { sn, data })
}

fn decode_html_entities(s: &str) -> String {
    let s = s
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");

    // Decode decimal numeric entities: &#NNNN;
    let dec_re = Regex::new(r"&#(\d+);").unwrap();
    let s = dec_re.replace_all(&s, |caps: &regex::Captures| {
        caps.get(1)
            .and_then(|m| m.as_str().parse::<u32>().ok())
            .and_then(char::from_u32)
            .map(|c| c.to_string())
            .unwrap_or_else(|| caps[0].to_string())
    });

    // Decode hex numeric entities: &#xHHHH;
    let hex_re = Regex::new(r"(?i)&#x([0-9a-f]+);").unwrap();
    hex_re
        .replace_all(&s, |caps: &regex::Captures| {
            caps.get(1)
                .and_then(|m| u32::from_str_radix(m.as_str(), 16).ok())
                .and_then(char::from_u32)
                .map(|c| c.to_string())
                .unwrap_or_else(|| caps[0].to_string())
        })
        .to_string()
}
