//! MapleLink CLI - Headless Beanfun launcher client.

mod beanfun;
mod clipboard;
mod crypto;
mod qr;
mod session;

use std::time::Duration;
use clap::{Parser, Subcommand};
use session::{CliGameAccount, CliSession};

#[derive(Parser)]
#[command(
    name = "maplelink-cli",
    version = "0.6.3",
    about = "MapleLink CLI - Headless Beanfun launcher client",
    long_about = "Fast, lightweight and scriptable CLI for Beanfun authentication and game credentials."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Login to Beanfun via QR Code
    Login {
        /// Automatically fetch OTP after login (specify account index 1..N or Account ID)
        #[arg(long, value_name = "ACCOUNT", num_args = 0..=1)]
        otp: Option<Option<String>>,
    },
    /// List all MapleStory game accounts
    ListAccounts,
    /// Get dynamic one-time password (OTP) for game login
    GetOtp {
        /// Account index (1, 2, ...) or Account ID
        account: String,
    },
    /// Check authentication status and token validity
    Status,
    /// Invalidate server session and remove local credentials
    Logout,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Login { otp } => handle_login(otp).await,
        Commands::ListAccounts => handle_list_accounts().await,
        Commands::GetOtp { account } => handle_get_otp(&account).await,
        Commands::Status => handle_status().await,
        Commands::Logout => handle_logout().await,
    }
}

async fn handle_login(otp_arg: Option<Option<String>>) {
    // Smart mode: If --otp is specified and session is already valid, skip QR scan
    if let Some(ref target_opt) = otp_arg {
        if let Ok(session) = session::load_session() {
            if !session.is_expired() {
                let client = beanfun::BeanfunClient::from_session(&session);
                if let Ok(true) = client.check_status().await {
                    println!("[*] 偵測到現有 Session 仍有效，略過掃碼登入。");
                    let target_str = target_opt.as_deref();
                    execute_get_otp(&client, &session, target_str).await;
                    return;
                }
            }
        }
    }

    let client = beanfun::BeanfunClient::new();
    println!("[*] 正在向 Beanfun 伺服器申請登入 QR Code...");

    let qr_data = match client.start_qr_login().await {
        Ok(data) => data,
        Err(e) => {
            eprintln!("[!] 取得 QR Code 失敗: {e}");
            std::process::exit(1);
        }
    };

    match qr::render_terminal_qr(&qr_data.deeplink) {
        Ok(qr_str) => {
            println!("{qr_str}");
        }
        Err(e) => {
            eprintln!("[!] 無法渲染終端 QR Code: {e}");
        }
    }

    println!("[>] Beanfun DeepLink (可複製至手機開啟):");
    println!("    {}", qr_data.deeplink);
    println!();
    println!("[*] 請使用 Beanfun App 掃描上方二維碼，或在手機點擊連結確認...");

    let start_time = std::time::Instant::now();
    let timeout = Duration::from_secs(180);

    let mut session = loop {
        if start_time.elapsed() > timeout {
            eprintln!("\n[!] 登入逾時 (超過 3 分鐘)，請重新執行登入。");
            std::process::exit(1);
        }

        tokio::time::sleep(Duration::from_millis(2000)).await;

        match client
            .poll_qr_status(&qr_data.session_key, &qr_data.verification_token)
            .await
        {
            Ok(beanfun::QrPollStatus::Confirmed) => {
                println!("[+] 手機認證成功！正在完成登入程序...");
                match client.complete_qr_login(&qr_data.session_key).await {
                    Ok(s) => break s,
                    Err(e) => {
                        eprintln!("[!] 完成登入失敗: {e}");
                        std::process::exit(1);
                    }
                }
            }
            Ok(beanfun::QrPollStatus::Expired) => {
                eprintln!("\n[!] QR Code 憑證已過期，請重新執行登入。");
                std::process::exit(1);
            }
            Ok(beanfun::QrPollStatus::Pending) => {
                print!(".");
                use std::io::Write;
                let _ = std::io::stdout().flush();
            }
            Err(_) => {
                // Ignore transient network hiccups
            }
        }
    };

    println!();
    println!("[+] 登入成功！歡迎，{}。", session.account_name);

    // Fetch game accounts right after login
    let authed_client = beanfun::BeanfunClient::from_session(&session);
    match authed_client.get_game_accounts().await {
        Ok(accounts) => {
            println!("[+] 成功載入 {} 個遊戲帳號。", accounts.len());
            session.cached_accounts = accounts;
        }
        Err(e) => {
            eprintln!("[!] 載入遊戲帳號時發生警告: {e}");
        }
    }

    if let Err(e) = session::save_session(&session) {
        eprintln!("[!] 儲存 Session 失敗: {e}");
    } else {
        println!("[+] Session 已安全儲存至本機。");
    }

    // Execute OTP if requested
    if let Some(target_opt) = otp_arg {
        println!();
        execute_get_otp(&authed_client, &session, target_opt.as_deref()).await;
    }
}

async fn handle_list_accounts() {
    let mut session = match session::load_session() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[!] {e}");
            std::process::exit(1);
        }
    };

    if session.is_expired() {
        eprintln!("[!] 本地 Session 已過期，請先執行 'maplelink-cli login' 重新登入。");
        std::process::exit(1);
    }

    let client = beanfun::BeanfunClient::from_session(&session);
    println!("[*] 正在從 Beanfun 獲取最新帳號清單...");

    let accounts = match client.get_game_accounts().await {
        Ok(accs) => {
            session.cached_accounts = accs.clone();
            let _ = session::save_session(&session);
            accs
        }
        Err(e) => {
            eprintln!("[!] 線上查詢失敗 ({e})，使用本地快取帳號清單:");
            session.cached_accounts.clone()
        }
    };

    if accounts.is_empty() {
        println!("[-] 目前未找到任何遊戲帳號。");
        return;
    }

    print_accounts_table(&accounts);
}

fn str_display_width(s: &str) -> usize {
    s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

fn pad_display(s: &str, target_width: usize) -> String {
    let width = str_display_width(s);
    if width >= target_width {
        s.to_string()
    } else {
        format!("{}{}", s, " ".repeat(target_width - width))
    }
}

fn print_accounts_table(accounts: &[CliGameAccount]) {
    println!();
    println!(
        "{:<4} {:<8} {:<10} {:<22} {}",
        "No.", "Status", "SN", "Account ID", pad_display("Display Name", 24)
    );
    println!("{}", "-".repeat(70));

    for (i, acc) in accounts.iter().enumerate() {
        println!(
            "{:<4} {:<8} {:<10} {:<22} {}",
            i + 1,
            acc.status,
            acc.sn,
            acc.id,
            pad_display(&acc.display_name, 24)
        );
    }
    println!("{}", "-".repeat(70));
    println!("共 {} 個遊戲帳號 (可使用 'maplelink-cli get-otp <No>' 取得動態密碼)", accounts.len());
}

async fn handle_get_otp(target: &str) {
    let session = match session::load_session() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[!] {e}");
            std::process::exit(1);
        }
    };

    if session.is_expired() {
        eprintln!("[!] 本地 Session 已過期，請執行 'maplelink-cli login' 重新登入。");
        std::process::exit(1);
    }

    let client = beanfun::BeanfunClient::from_session(&session);
    execute_get_otp(&client, &session, Some(target)).await;
}

async fn execute_get_otp(
    client: &beanfun::BeanfunClient,
    session: &CliSession,
    target: Option<&str>,
) {
    let accounts = if session.cached_accounts.is_empty() {
        client.get_game_accounts().await.unwrap_or_default()
    } else {
        session.cached_accounts.clone()
    };

    if accounts.is_empty() {
        eprintln!("[!] 找不到任何遊戲帳號，無法獲取 OTP。");
        return;
    }

    let selected_account = match target {
        Some(t) => {
            // Check if input is a 1-based index (e.g. "1", "2")
            if let Ok(idx) = t.parse::<usize>() {
                if idx >= 1 && idx <= accounts.len() {
                    &accounts[idx - 1]
                } else {
                    eprintln!("[!] 序號超出範圍 (1 ~ {})", accounts.len());
                    return;
                }
            } else {
                // Match by Account ID or SN
                accounts.iter().find(|a| a.id.eq_ignore_ascii_case(t) || a.sn == t)
                    .unwrap_or_else(|| {
                        eprintln!("[!] 找不到符合 ID 或 SN 為 '{t}' 的帳號");
                        print_accounts_table(&accounts);
                        std::process::exit(1);
                    })
            }
        }
        None => {
            // If only 1 account exists, automatically select it
            if accounts.len() == 1 {
                &accounts[0]
            } else {
                eprintln!("[!] 帳號下有多個遊戲帳號，請指定序號或 ID (例如: 'maplelink-cli get-otp 1'):");
                print_accounts_table(&accounts);
                return;
            }
        }
    };

    println!("[*] 正在獲取帳號 [{}] 的動態密碼...", selected_account.display_name);

    match client.get_otp(selected_account).await {
        Ok(otp) => {
            println!("========================================");
            println!("遊戲帳號: {} ({})", selected_account.id, selected_account.display_name);
            println!("動態密碼: {}", otp);
            println!("有效時間: 120 秒");
            println!("========================================");

            if clipboard::set_clipboard(&otp) {
                println!("[+] OTP 已成功複製到剪貼簿！");
            }
        }
        Err(e) => {
            eprintln!("[!] 取得 OTP 失敗: {e}");
            std::process::exit(1);
        }
    }
}

async fn handle_status() {
    let session = match session::load_session() {
        Ok(s) => s,
        Err(_) => {
            println!("Status:      NOT_LOGGED_IN (無本地 Session 紀錄)");
            println!("請先執行 'maplelink-cli login' 進行登入。");
            return;
        }
    };

    let remaining_secs = session.time_remaining_secs();
    let is_local_expired = session.is_expired();

    println!("Beanfun Account:  {}", session.account_name);
    println!("Session 過期時間: {} (本地時間)", session.expires_at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S"));

    if is_local_expired {
        println!("Auth Token:       EXPIRED (已超過本地有效期)");
        println!("請執行 'maplelink-cli login' 重新登入。");
        return;
    }

    let client = beanfun::BeanfunClient::from_session(&session);
    print!("Auth Token:       ");

    match client.check_status().await {
        Ok(true) => {
            let hours = remaining_secs / 3600;
            let mins = (remaining_secs % 3600) / 60;
            println!("VALID (伺服器驗證通過，剩餘約 {hours} 小時 {mins} 分)");
        }
        Ok(false) => {
            println!("INVALID (伺服器已註銷此 Token)");
            println!("請執行 'maplelink-cli login' 重新登入。");
        }
        Err(e) => {
            println!("CHECK_FAILED ({e})");
        }
    }

    if !session.cached_accounts.is_empty() {
        println!("遊戲帳號數:       {} 個已快取", session.cached_accounts.len());
    }
}

async fn handle_logout() {
    let session = match session::load_session() {
        Ok(s) => s,
        Err(_) => {
            println!("[-] 目前未登入，無需登出。");
            return;
        }
    };

    println!("[*] 正在向 Beanfun 伺服器註銷 Session...");
    let client = beanfun::BeanfunClient::from_session(&session);

    let _ = client.logout().await;
    println!("[+] 伺服器端 Token 註銷完成。");

    match session::delete_session() {
        Ok(_) => println!("[+] 已清除本地 Session 快取。您已安全登出。"),
        Err(e) => eprintln!("[!] 清除本地 Session 快取失敗: {e}"),
    }
}
