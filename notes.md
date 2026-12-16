# Журнал работ по проекту DiDonate (`S:\AICore\DiDonate\`)

## 2026-12-16 — Проектирование, структура монорепозитория и планы разработки

- **Когда делали:** 2026-12-16 20:35 (UTC+3)
- **Что делали:**
  - Создана базовая структура монорепозитория `S:\AICore\DiDonate\`:
    - Корневые файлы: `.gitignore`, `README.md`, `STRUCTURE.md`, `ROADMAP.md`, `notes.md`.
    - Спецификации `docs/`: `01-ARCHITECTURE.md`, `02-SECURITY-PRIVACY.md`, `03-WEB-AND-QR-SPEC.md`, `04-DESKTOP-AND-BANKS.md`, `05-WIDGETS-AND-INTEGRATIONS.md`, `06-DATABASE-AND-API.md`.
    - Каркасы модулей с `README.md` и `.gitkeep`: `apps/api`, `apps/web`, `apps/desktop`, `crates/donate-core`, `crates/bank-adapters`, `crates/integrations`, `infra`.
  - Проверены установленные на ПК инструменты разработки: `rustc 1.100.0`, `cargo 1.100.0`, `node v26.7.0`, `npm 12.2.0`, `git 2.55.0` (`pnpm` отсутствует).
- **Почему и зачем:**
  - Сформировать единый фундамент для нового сервиса прямых донатов по номеру карты (сайт с Twitch OAuth + QR-кодом и десктопное приложение на Rust с локальным парсингом банков, настраиваемыми OBS-виджетами и интеграцией DonationAlerts API).
- **Итог / важные детали:**
  - Выбрана архитектура **Zero-Knowledge / Local-First**: сервер (`axum` + PostgreSQL) хранит только Twitch-профиль и публичные номера карт; тексты сообщений донатеров передаются на телефон через `#hash` в QR-коде (не уходят на сервер); вся банковская сессия, история донатов, виджеты и токены DA живут локально на ПК стримера (`Tauri v2` + `WebView2` + `SQLCipher` + Windows Credential Manager).
  - Для защиты стримеров предусмотрены WinAPI `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, CSS-блюр баланса, строгий URL Allowlist банков, двухконтурный read-only парсинг (`XHR/fetch` + `MutationObserver`), `BaselineSync` и дедупликация по `SHA-256`.
  - Код приложений пока не генерировался — проект полностью готов к старту **Фазы 0** по [ROADMAP.md](ROADMAP.md).

---

## 2026-12-16 (21:06 MSK) — Ребрендинг в DiDonate, GitHub Actions (CI-only) и поддомен `https://di.mjkey.ru`

- **Когда делали:** 2026-12-16 20:55–21:08 (UTC+3)
- **Что делали:**
  - Каталог переименован из `S:\AICore\direct-donate\` в `S:\AICore\DiDonate\`, во всех документах обновлён бренд `DiDonate`.
  - Создан [AGENTS.md](AGENTS.md) с жёстким правилом **CI-Only**: запрет локальных сборок/тестов — вся компиляция, проверки и выпуск Windows-артефактов выполняются через GitHub Actions (`.github/workflows/ci.yml`), а изменения сразу деплоятся на `https://di.mjkey.ru` (`.github/workflows/deploy.yml`).
  - Созданы файлы инфраструктуры `infra/`: `placeholder/index.html`, `nginx/di.mjkey.ru.conf`, `docker-compose.prod.yml`, `.env.example`, обновлён `infra/README.md`.
  - Развёрнут поддомен **`di.mjkey.ru`** на сервере `ssh mysite` (`212.193.18.168`):
    - `/opt/didonate/placeholder/index.html` и `/opt/didonate/docker-compose.prod.yml`
    - `/etc/nginx/sites-available/di.mjkey.ru` → симлинк в `sites-enabled/`
    - Выпущен SSL-сертификат Let's Encrypt через `certbot --nginx -d di.mjkey.ru --redirect` (действует до `2027-03-16`).
    - Подтверждено: `http://di.mjkey.ru` → `301`, `https://di.mjkey.ru` → `HTTP/2 200 OK` с валидным TLS.
  - Зафиксированы утверждённые параметры: стек веба **Next.js (App Router)**, приоритет банков Фазы 3 (**Т-Банк**, **Сбербанк Онлайн**, **Альфа-Банк** + `generic`), репозиторий `https://github.com/MjKey/DiDonate`.
