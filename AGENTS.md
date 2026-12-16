# AGENTS.md — Инструкции для работы над проектом DiDonate

Этот файл фиксирует ключевые правила разработки и развёртывания проекта **DiDonate** (`S:\AICore\DiDonate\`).

---

## 1. Идентификаторы проекта
- **Название:** DiDonate
- **GitHub репозиторий:** `https://github.com/MjKey/DiDonate`
- **Продакшен-домен:** `https://di.mjkey.ru`
- **Сервер деплоя:** `ssh mysite` (`212.193.18.168`), рабочий каталог на VPS: `/opt/didonate`
  - Внутренние порты за `nginx`: Web (`apps/web`) → `127.0.0.1:3110`, API (`apps/api`) → `127.0.0.1:3111`.

---

## 2. ЖЁСТКОЕ ПРАВИЛО: Никаких локальных сборок и тестов!
- **ЗАПРЕЩЕНО** запускать на локальном ПК `cargo build`, `cargo check`, `cargo test`, `cargo clippy`, `tauri build`, `npm run build`, `npm test` и т.п.
- Вся компиляция, линтинг, юнит-тесты и сборка Windows-приложения выполняются **исключительно на GitHub Actions** (`.github/workflows/ci.yml`).
- Пользователь скачивает готовые бинарники и установщики со вкладки **GitHub Actions → Artifacts**.
- После пуша в `main` всегда проверяй статус workflows на GitHub.

---

## 3. Непрерывный деплой на `https://di.mjkey.ru`
- Любые завершённые изменения серверной части (`apps/api`, `apps/web`, `infra/`) **сразу деплоятся на `https://di.mjkey.ru`** (через `.github/workflows/deploy.yml` и/или синхронизацию с `ssh mysite` при обновлении `nginx`/`docker-compose`).

---

## 4. Стек и принципы архитектуры
- **Стек:**
  - `apps/api`: Rust (`axum` + `tokio` + `sqlx` + PostgreSQL)
  - `apps/web`: **Next.js (App Router)** + TypeScript + Tailwind CSS
  - `apps/desktop`: Rust (`Tauri v2` + `WebView2` + `SQLCipher` + встроенный `axum` сервер для OBS) + React/TS
  - `crates/donate-core`: общее ядро (реестр банков, Luhn, форматтер/парсер комментариев)
  - `crates/bank-adapters`: read-only адаптеры банков (приоритет 1: Т-Банк `tbank`, Сбербанк Онлайн `sber`, Альфа-Банк `alfa` + `generic`)
  - `crates/integrations`: `DonationForwarder` (DonationAlerts API `custom_alert`, HMAC Webhooks, Twitch Chat)
- **Zero-Knowledge:** сервер не хранит банковские сессии/пароли, историю операций, балансы и тексты донатов (QR работает через `#hash`-фрагмент URL).
- **Stream-Safe:** `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` + CSS-блюр баланса и не-донатных операций.
- **Журнал работ:** все изменения и архитектурные решения фиксируются в `S:\AICore\DiDonate\notes.md`.
