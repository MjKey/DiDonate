# 08 — Внутренний аудит безопасности DiDonate (`v1.0`)

Документ фиксирует выполненные проверки безопасности перед релизом `v1.0`.

## 1. Zero-Knowledge и приватность данных
- **Донат-сообщения и никнеймы:** передаются через `#hash`-фрагмент URL (`#v=1&b=...&n=...&m=...`) на клиенте `apps/web` и не отправляются на сервер `apps/api`.
- **Банковские креды и история операций:** не покидают локальный ПК. Изолированные профили WebView2 хранятся локально в `%LOCALAPPDATA%\DiDonate\webview-profiles\<bank>\`.
- **Режим `app_only`:** при выборе «Только в приложении» карты удаляются из PostgreSQL (`payment_methods`) и транслируются на публичную страницу только через оперативную память relay-канала с TTL 60 с.

## 2. Защита от утечек секретов и токенов в логах
- **API (`apps/api`):**
  - Токены сессий (`sessions`), OAuth-состояния (`oauth_states`) и одноразовые коды desktop-авторизации (`desktop_auth_codes`) хранятся в PostgreSQL исключительно в виде SHA-256 хэшей.
  - В `audit_logs` и HTTP-логах не фиксируются номера карт, куки, `Authorization`-заголовки и тексты донатов.
- **Desktop (`apps/desktop`):**
  - Мастер-ключ локальной БД `SQLCipher` (256-bit), токен desktop-сессии Twitch, токен OBS-виджетов (256-bit), токен DonationAlerts, HMAC-секрет Webhook и токен Twitch Chat хранятся в **Windows Credential Manager** (DPAPI, `secrets.rs`).
  - В UI (`integrations_get_state`, `obs_status`) токены интеграций не передаются обратно на фронтенд (передаются только булевы флаги `has_token`/`has_secret`), а токен OBS маскируется по умолчанию.

## 3. Защита от XSS-инъекций
- **Web (`apps/web`) и Ядро (`crates/donate-core`):**
  - Функция `donate_core::escape_html` экранирует `&`, `<`, `>`, `"`, `'`.
- **OBS-виджеты (`apps/desktop/src-tauri/assets/widgets/`):**
  - Во всех стандартных виджетах (`alert.html`, `goal.html`, `stats.html`, `ticker.html`) пользовательские поля (`donor_name`, `message`, `amount_formatted`) вставляются строго через `textContent`.
  - В режиме кастомного шаблона AlertBox (`widgets::render_custom_template`) значения плейсхолдеров `{{donor}}`, `{{amount}}`, `{{currency}}`, `{{message}}`, `{{bank}}` проходят обязательное экранирование через `donate_core::escape_html` в Rust (покрыто тестом `custom_template_escapes_xss`).
  - Настроен строгий заголовок `Content-Security-Policy` для виджетов (`default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; media-src 'self'`).

## 4. Защита локального OBS-сервера и медиафайлов (`obs_server.rs`)
- **Привязка:** слушает строго `127.0.0.1:39110`.
- **Защита от DNS Rebinding:** обязательная проверка единственного заголовка `Host: 127.0.0.1:39110` и `Origin` (отсутствует или `http://127.0.0.1:39110`). Чужие `Host`/`Origin` получают `403 Forbidden`.
- **Авторизация:** обязательный 256-bit токен (`?token=...` или `Authorization: Bearer ...`), проверено unit-тестами `obs_server::tests`.
- **Защита от Path Traversal (`/media/{file_id}`):** строгая проверка имени файла (`validate_media_filename` запрещает `..`, `/`, `\`, не-ASCII символы и проверяет белый список расширений `png/gif/webp/webm/mp4/mp3/wav/ogg`, покрыто тестами `media_filename_rejects_traversal` и `obs_server::tests`).

## 5. Защита банковских окон и дедупликация
- **Allowlist доменов:** навигация внутри банковских WebView ограничена строгим списком HTTPS-доменов (`is_url_allowed`) и логируется в `NetworkAuditLog`.
- **Stream-Safe:** применяется WinAPI `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` с диагностикой в UI + инжект CSS-блюра балансов и счетов (`__didonateSetBlur`).
- **Локальная БД `SQLCipher`:** шифрование AES-256 через `bundled-sqlcipher-vendored-openssl`, проверка неверного ключа в тесте `encrypted_db_roundtrip_and_wrong_key`.
- **Атомарная дедупликация:** `seen_transactions` + `donations` с `UNIQUE(dedup_key)` в одной SQLite-транзакции (`record_bank_donation_atomic`).
