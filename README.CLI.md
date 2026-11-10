# MapleLink CLI Mode

<p align="center">
  <b>MapleLink 命令列介面 — 輕量、極速、支援自動化的 Beanfun 終端工具</b>
</p>

<p align="center">
  相容 <b>Windows</b> 與 <b>Linux</b> · 無需啟動圖形介面 (Headless) · 支援終端 QR Code 掃描與腳本整合
</p>

---

## 📖 目錄

- [簡介](#-簡介)
- [特色亮點](#-特色亮點)
- [快速開始](#-快速開始)
- [指令詳細說明](#-指令詳細說明)
  - [`maplelink login`](#1-maplelink-login)
  - [`maplelink login --otp`](#2-maplelink-login---otp-一鍵模式)
  - [`maplelink list-accounts`](#3-maplelink-list-accounts)
  - [`maplelink get-otp`](#4-maplelink-get-otp)
  - [`maplelink status`](#5-maplelink-status)
  - [`maplelink logout`](#6-maplelink-logout)
- [跨平台支援 (Windows & Linux)](#-跨平台支援-windows--linux)
- [腳本與自動化應用範例](#-腳本與自動化應用範例)
- [安全性與資料儲存](#-安全性與資料儲存)

---

## 💡 簡介

**MapleLink CLI Mode** 是 MapleLink 啟動器的無頭（Headless）命令列模式。

有別於需要載入 WebView2 / GUI 視窗的圖形介面，CLI 模式直接運行在命令列環境中，透過終端機即可完成 **QR Code 掃描登入**、**查詢遊戲帳號**、**極速獲取遊戲動態密碼 (OTP)** 與 **登入狀態檢查**。

無論是在 Windows 上搭配快速啟動腳本，還是在 Linux (如 NAS、Steam Deck、個人伺服器) 上進行自動化查詢，都能獲得毫秒級的響應速度。

---

## ✨ 特色亮點

- ⚡ **極速輕巧**：不啟動 GUI 視窗與 Web 引擎，執行秒開秒關。
- 📱 **終端繪製 QR Code**：直接在終端機渲染 ANSI/Unicode 方塊二維碼，手機打開 Beanfun App 即可直接對著螢幕掃碼。
- 🔗 **DeepLink 支援**：同時印出 `gamania://` 專屬連結，點擊或複製即可在行動裝置快速開啟認證。
- 🚀 **智慧一鍵登入 + 取 OTP**：使用 `maplelink login --otp 1`，Token 有效時秒回傳 OTP，失效時自動進入掃碼流程，掃完立即印出密碼！
- 📋 **自動複製剪貼簿**：取得動態密碼時自動寫入系統剪貼簿，切換回遊戲直接 `Ctrl + V` 貼上。
- 🐧 **跨平台相容**：底層網路協議與加密邏輯純 Rust 實作，原生支援 Windows 與 Linux。

---

## 🚀 快速開始

### 基本指令清單

```bash
# 1. 掃描 QR Code 登入 Beanfun
maplelink-cli login

# 2. 一鍵登入並取得 1 號帳號的 OTP（Token 有效時免掏手機）
maplelink-cli login --otp 1

# 3. 檢視帳號下的所有楓之谷遊戲帳號
maplelink-cli list-accounts

# 4. 取得指定帳號的 OTP 動態密碼
maplelink-cli get-otp 1             # 依列表序號獲取
maplelink-cli get-otp game_acc_01   # 依帳號 ID 獲取

# 5. 檢查目前 Session 登入有效狀態與剩餘時間
maplelink-cli status

# 6. 註銷伺服器端 Session 並登出
maplelink-cli logout
```

---

## 🛠️ 指令詳細說明

### 1. `maplelink-cli login`

發起 Beanfun QR Code 登入流程。終端機會印出 QR Code 與 `gamania://` 連結，並自動開始輪詢等待手機 App 確認。

```bash
$ maplelink-cli login
```

**輸出範例：**
```text
[*] 正在向 Beanfun 伺服器申請登入 QR Code...

  ▄▄▄▄▄▄▄  ▄  ▄▄ ▄▄▄▄▄▄▄
  █ ▄▄▄ █ ▀▄ ▄██ █ ▄▄▄ █
  █ ███ █ █▀▀▀▀█ █ ███ █
  █▄▄▄▄▄█ █ █ █▀ █▄▄▄▄▄█
  ▄▄▄▄▄ ▄ ▄▀▄█▄█ ▄ ▄ ▄ ▄
  ██ ▄ ▀▄█ ▀ █▀█▀██▀▀▀ █
  ▄▄▄▄▄▄▄ █▄▀▀▀▄ ▄▄ ▄▀▄█
  █ ▄▄▄ █ ▄ █▄▀█▀██▀█▀▀█
  █ ███ █ █▀▀█ ▄▄█▀▀█▀██
  █▄▄▄▄▄█ █▄ █ ▄ ▄▄█ ▄██

[>] Beanfun DeepLink (可點擊或複製至手機開啟):
    gamania://app/login?data=eyJwU0tleSI6...

[*] 請使用 Beanfun App 掃描上方二維碼，或點擊連結確認...
[>] 等待確認中... [確認成功]
[+] 登入成功！歡迎，TW User。
[+] 已載入 2 個遊戲帳號，Session 已保存至本機。
```

---

### 2. `maplelink-cli login --otp` (一鍵模式)

**玩家最推薦的日常指令！** 將登入與取 OTP 結合成單一操作，並具備智慧判斷：

```bash
# 取得列表第 1 個帳號的 OTP
$ maplelink-cli login --otp 1

# 或指定帳號 ID
$ maplelink-cli login --otp game_acc_01
```

- **若 Session 仍在有效期內（免掃碼）**：
  直接跳過 QR Code 流程，1 秒內印出 OTP！
  ```text
  [*] 偵測到現有 Session 仍有效，略過掃碼登入。
  [*] 正在獲取帳號 [1] 的動態密碼...
  ========================================
  遊戲帳號: game_acc_01 (我的本尊英雄)
  動態密碼: 84920183
  有效時間: 120 秒
  ========================================
  [+] OTP 已成功複製到剪貼簿！
  ```

- **若 Session 已過期或初次使用**：
  自動印出 QR Code 等待手機確認，確認成功的瞬間自動接續印出 OTP，一步到位。

> [!TIP]
> 如果你的 Beanfun 帳號下**只有 1 個遊戲帳號**，直接執行 `maplelink-cli login --otp` 即可，系統會自動選取唯一的帳號。

---

### 3. `maplelink-cli list-accounts`

列出當前登入之 Beanfun 帳號下所屬的所有新楓之谷遊戲帳號。

```bash
$ maplelink-cli list-accounts
```

**輸出範例：**
```text
No.  Status  SN        Account ID      Display Name
-------------------------------------------------------
1    Normal  1234567   game_acc_01     我的本尊英雄
2    Normal  1234568   game_acc_02     主教分身
3    Normal  1234569   game_acc_03     戰地倉庫帳
-------------------------------------------------------
共 3 個遊戲帳號 (可使用 'maplelink-cli get-otp <No>' 取得密碼)
```

---

### 4. `maplelink-cli get-otp`

依據序號或帳號 ID 取得楓之谷單次登入動態密碼 (OTP)。

```bash
# 依據 list-accounts 顯示的序號
$ maplelink-cli get-otp 1

# 依據帳號 ID
$ maplelink-cli get-otp game_acc_01
```

**輸出範例：**
```text
[*] 正在獲取帳號 [1] 的動態密碼...
========================================
遊戲帳號: game_acc_01 (我的本尊英雄)
動態密碼: 47291038
有效時間: 120 秒
========================================
[+] OTP 已成功複製到剪貼簿！
```

---

### 5. `maplelink-cli status`

檢查本地儲存之 Session 狀態，並向遊戲橘子伺服器驗證 Auth Token 是否仍然有效。

```bash
$ maplelink-cli status
```

**輸出範例：**
```text
Beanfun Account:  TW User
Auth Token:       VALID (已通過伺服器驗證)
Session 過期時間: 2026-10-22 23:45:10 (剩餘約 5 小時 23 分)
遊戲帳號數:       3 個已快取
```

若已過期或被伺服器註銷：
```text
Auth Token:       EXPIRED (Token 已過期或在伺服器端註銷)
請執行 'maplelink-cli login' 重新登入。
```

---

### 6. `maplelink-cli logout`

主動向遊戲橘子伺服器註銷目前 Session，並抹除本地的登入暫存檔。

```bash
$ maplelink-cli logout
```

**輸出範例：**
```text
[*] 正在向 Beanfun 伺服器註銷 Session...
[+] 伺服器端 Token 註銷完成。
[+] 已清除本地 Session 快取。您已安全登出。
```

---

## 🐧 跨平台支援 (Windows & Linux)

MapleLink CLI 支援在 Windows 與 Linux 雙平台無差別執行：

### 1. 跨平台相容性總覽

| 功能項目 | Windows | Linux | 說明 |
| :--- | :---: | :---: | :--- |
| **QR Code 終端繪製** | ✅ | ✅ | 採用 Unicode/ANSI 區塊字元，相容絕大多數終端機 |
| **Beanfun 登入與輪詢** | ✅ | ✅ | 標準 HTTPS / Web API |
| **帳號清單與狀態** | ✅ | ✅ | 純文字解析與伺服器 Ping |
| **GGM 驗證與 OTP 取得** | ✅ | ✅ | Linux 下自動載入遠端完整性特徵與純 Rust DES 解密 |
| **剪貼簿自動複製** | ✅ (Win32) | ✅ (X11/Wayland/選用) | Linux 無桌面環境 (如 SSH) 自動降級僅終端輸出，不影響執行 |

### 2. 執行與編譯環境

- **Session 檔案儲存位置**：
  - Linux: 遵循 XDG 規範，儲存於 `~/.config/maplelink/cli_session.json`。
  - Windows: 儲存於 `%LOCALAPPDATA%\com.maplelink.app\cli_session.json`。
- **純 CLI 編譯（無 GUI 依賴）**：
  在 Linux 伺服器或輕量環境下，可直接編譯純 CLI binary（`maplelink-cli`），無需安裝 GTK3 或 WebKitGTK 等圖形開發庫：
  ```bash
  # 編譯出 release 版 maplelink-cli
  cargo build --release -p maplelink-cli
  
  # 編譯產物路徑：
  # ./target/release/maplelink-cli
  ```

---

## 🤖 腳本與自動化應用範例

### 範例 1：Windows PowerShell 快速登入捷徑

建立一個 `maple.ps1`：
```powershell
# 一鍵登入本尊並自動複製 OTP
maplelink-cli login --otp 1

# 若遊戲已開啟，自動聚焦視窗並貼上 (可自由擴充)
Write-Host "請於遊戲登入介面按下 Ctrl+V 貼上密碼"
```

### 範例 2：Linux Bash 搭配通知機器人 (Discord / Telegram)

在 Linux 主機上定時或手動觸發獲取 OTP 並推播：
```bash
#!/usr/bin/env bash

# 取得 OTP 輸出並提取密碼
OTP_OUTPUT=$(maplelink-cli get-otp 1)
OTP=$(echo "$OTP_OUTPUT" | grep "動態密碼:" | awk '{print $2}')

if [ -n "$OTP" ]; then
    echo "成功取得 OTP: $OTP"
    # 可傳送至您的私人 Discord Webhook 或 Telegram Bot
    # curl -H "Content-Type: application/json" -X POST -d "{\"content\":\"新楓之谷 OTP: $OTP\"}" $DISCORD_WEBHOOK
else
    echo "取得失敗，請檢查登入狀態: maplelink-cli status"
fi
```

---

## 🔒 安全性與資料儲存

1. **不儲存任何帳號密碼**：
   CLI 模式完全採用 **官方 QR Code 授權**，不會在任何地方儲存或傳輸您的 Beanfun 帳號與明文密碼。
2. **本地 Session 保護**：
   登入後僅保存用於與橘子伺服器通訊的 `bfWebToken` 與暫存 Session，並僅儲存於當前使用者的個人設定目錄中。
3. **主動註銷機制**：
   在公用電腦或測試環境使用完畢後，執行 `maplelink-cli logout` 即可立即讓伺服器端 Token 失效，避免被未授權存取。
