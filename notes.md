# Журнал работ по проекту DiDonate (`S:\AICore\DiDonate\`)

## 2026-12-16 - Проектирование, структура монорепозитория и планы разработки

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
  - Код приложений пока не генерировался - проект полностью готов к старту **Фазы 0** по [ROADMAP.md](ROADMAP.md).

---

## 2026-12-16 (21:06 MSK) - Ребрендинг в DiDonate, GitHub Actions (CI-only) и поддомен `https://di.mjkey.ru`

- **Когда делали:** 2026-12-16 20:55–21:08 (UTC+3)
- **Что делали:**
  - Каталог переименован из `S:\AICore\direct-donate\` в `S:\AICore\DiDonate\`, во всех документах обновлён бренд `DiDonate`.
  - Создан [AGENTS.md](AGENTS.md) с жёстким правилом **CI-Only**: запрет локальных сборок/тестов - вся компиляция, проверки и выпуск Windows-артефактов выполняются через GitHub Actions (`.github/workflows/ci.yml`), а изменения сразу деплоятся на `https://di.mjkey.ru` (`.github/workflows/deploy.yml`).
  - Созданы файлы инфраструктуры `infra/`: `placeholder/index.html`, `nginx/di.mjkey.ru.conf`, `docker-compose.prod.yml`, `.env.example`, обновлён `infra/README.md`.
  - Развёрнут поддомен **`di.mjkey.ru`** на сервере `ssh mysite` (`212.193.18.168`):
    - `/opt/didonate/placeholder/index.html` и `/opt/didonate/docker-compose.prod.yml`
    - `/etc/nginx/sites-available/di.mjkey.ru` → симлинк в `sites-enabled/`
    - Выпущен SSL-сертификат Let's Encrypt через `certbot --nginx -d di.mjkey.ru --redirect` (действует до `2027-03-16`).
    - Подтверждено: `http://di.mjkey.ru` → `301`, `https://di.mjkey.ru` → `HTTP/2 200 OK` с валидным TLS.
  - Зафиксированы утверждённые параметры: стек веба **Next.js (App Router)**, приоритет банков Фазы 3 (**Т-Банк**, **Сбербанк Онлайн**, **Альфа-Банк** + `generic`), репозиторий `https://github.com/MjKey/DiDonate`.

---

## 2026-12-16 (21:39 MSK) - Завершение Фазы 0: Workspace, `donate-core`, деплой `di.mjkey.ru` и CI-артефакты

- **Когда делали:** 2026-12-16 21:18–21:40 (UTC+3)
- **Что делали:**
  - Создан Cargo Workspace (`Cargo.toml`, `rustfmt.toml`, `.dockerignore`) и крейты:
    - `crates/donate-core`: реестр 8 банков (`BankCode`, `BankMeta`), валидация карт по Луну + определение ПС (`Mir`, `Visa`, `Mastercard`, `UnionPay`), форматтер/парсер комментариев `Благотворительный донат [Подарок] ...`, HTML-экранирование, 30+ unit и integration тестов.
    - `crates/bank-adapters`: `BankSessionState`, `RawBankTransaction`, SHA-256 `compute_dedup_key`, `is_domain_allowed` с тестами.
    - `crates/integrations`: `NormalizedDonation`, `DonationForwarder` trait, `format_da_custom_alert_header` с тестами.
  - Созданы и запущены через GHCR + `docker-compose` на `mysite`:
    - `apps/api` (`axum`, `/health`, `/api/v1/health`, `/api/v1/banks`, `127.0.0.1:3111`).
    - `apps/web` (Next.js 15 App Router + Tailwind CSS + живое клиентское демо комментария, `127.0.0.1:3110`).
    - `apps/desktop` (Tauri v2 + React/TS + сгенерированные иконки + IPC команды к `donate-core`).
  - На сервере `mysite` создан `/opt/didonate/.env`, обновлён `/etc/nginx/sites-available/di.mjkey.ru` на проксирование `/api/` → `3111` и `/` → `3110` (проверено: `https://di.mjkey.ru` и `/api/v1/banks` отдают `200 OK`).
  - В `crates/donate-core/src/comment.rs` исправлена функция `split_dash_separator` (поиск самого раннего разделителя по позиции, а не по порядку в списке).
- **Итог / важные детали:**
  - Компилируется и тестируется строго на GitHub Actions; на момент фиксации финишный прогон CI + Deploy поставлен на проверку через `gh`.

---

## 2026-12-16 (22:12 MSK) - Завершение Фазы 1: PostgreSQL, Twitch OAuth, ЛК стримера, `/u/[slug]` и QR Mobile Copy Mode

- **Когда делали:** 2026-12-16 21:53–22:15 (UTC+3)
- **Что делали:**
  - На сервере `mysite` в `/opt/didonate/.env` (`chmod 600`) прописаны `TWITCH_CLIENT_ID` и `TWITCH_CLIENT_SECRET` (в репозиторий секреты не записывались).
  - В `apps/api`:
    - Добавлена миграция `migrations/0001_init.sql` (`users`, `oauth_accounts`, `oauth_states`, `sessions`, `donation_pages`, `payment_methods`, `audit_logs`).
    - Реализована авторизация **Twitch OAuth 2.0 (Authorization Code + PKCE S256 + одноразовый `state`)** без лишних scope и без хранения токенов Twitch; HttpOnly сессии (`SHA-256`).
    - Реализован `rate_limit.rs`, валидация `slug`, CRUD ЛК (`/api/v1/me`, `/api/v1/me/page`, `/api/v1/me/payment-methods*`, `/api/v1/me/audit`) и публичный API (`/api/v1/public/pages/{slug}`).
  - В `apps/web`:
    - Главная страница с кнопкой входа через Twitch и `HeaderAuthButton`.
    - Личный кабинет (`/dashboard`): управление картами с живой проверкой Луна и порядком, редактор оформления и префикса донат-страницы, аудит изменений карт.
    - Публичная донат-страница (`/u/[slug]`): выбор банка, сборка комментария `Благотворительный донат [Подарок] ...` в реальном времени, локальная генерация QR с приватным `#hash` (`#v=1&b=...&n=...&m=...`) и **Mobile Copy Mode** для копирования карты и комментария в 2 тапа.
- **Проверка продакшена (`https://di.mjkey.ru`):**
  - В `didonate-db-1` подтверждены все 7 таблиц + `_sqlx_migrations`.
  - Проверены живые ответы: `/` → `200`, `/dashboard` → `200`, `/api/v1/health` → `200`, `/api/v1/banks` → `200`, `/api/v1/me` (без cookie) → `401`, `/api/v1/public/pages/nonexistent-check` → `404`, `/api/v1/auth/twitch` → `307` на Twitch OAuth.

---

## 2026-12-16 (22:30 MSK) - План: режимы хранения карт (`server` / `app_only`)

- **Когда делали:** 2026-12-16 22:27–22:35 (UTC+3)
- **Что делали:** по запросу пользователя добавлен в планы переключатель «хранить карты на сервере или только в приложении» с вопросом после регистрации. Создана спецификация [docs/07-CARD-STORAGE-MODES.md](docs/07-CARD-STORAGE-MODES.md), в [ROADMAP.md](ROADMAP.md) добавлена Фаза 1.5. Код не писался.
- **Почему и зачем:** дать стримерам вариант, где сервер вообще не хранит номера карт (режим `app_only`). Данные тогда живут только в запущенном приложении и передаются на сервер через WebSocket в оперативную память с TTL.
- **Итог / важные детали:**
  - Режим B: нет приложения, значит страница показывает «не в сети». Режим A работает как сейчас.
  - Честная оговорка: режим B защищает от утечки БД и бэкапов, но не от компрометации работающего процесса API.
  - Открытые вопросы (в docs/07, раздел 7): метаданные банка в офлайне, подписка «уведомить», смешанный режим.
  - Серверная часть (1.5.1–1.5.2) может идти до приложения, relay (1.5.3) требует Фазы 2.

- **2026-12-17 - Фаза 1.5 (часть 1): режимы хранения карт `server` / `app_only`:** добавлена миграция `0002_card_storage_mode.sql` (существующие пользователи сохраняют `server`, новые выбирают режим), модуль `apps/api/src/storage_mode.rs` с `GET/PUT /api/v1/me/storage-mode` и аудитом `storage_mode.change`. Добавление карт на сайте разрешено только в режиме `server`; после первого входа через Twitch API перенаправляет на `/onboarding/storage`, пока режим не выбран, а публичная страница не отдаётся. Публичный API возвращает `online` и `Cache-Control: no-store`; в `app_only` без relay-снимка (этап 1.5.3) страница показывает «Стример не в сети». В `apps/web` добавлены экран онбординга `/onboarding/storage`, баннер в ЛК, вкладка «Безопасность» с переключателем режима (A → B с картами заблокировано до этапа 1.5.4) и офлайн-состояние на `/u/[slug]` с автообновлением раз в 30 с. Проверка - через CI после пуша.

- **2026-12-17 - проверка Фазы 1.5.1–1.5.2 в CI и продакшене:** коммит `4cc1a81` - CI run `49907567707` и деплой `49907567883` завершились успешно. В продакшене: `/api/v1/health` → `200`, `/` → `200`, `/onboarding/storage` → `200`, `/api/v1/me/storage-mode` без cookie → `401`, несуществующая страница → `404`; публичная страница существующего профиля → `200`, `online: true`, `Cache-Control: no-store`. В `didonate-db-1`: миграции `1` и `2` применены, колонка `users.card_storage_mode` (`text`, nullable) есть, существующий пользователь имеет `server`. Пункты 1.5.1 и 1.5.2 отмечены выполненными в `ROADMAP.md`. Остаются 1.5.3 (relay) и 1.5.4 (миграция режимов), которые требуют десктопного приложения (Фаза 2).

- **2026-12-17 - Фазы 1.5.3–1.5.4 (серверная часть) и подготовка Фазы 2.1:** добавлена миграция `0003_desktop_auth_codes.sql` (одноразовые SHA-256-хэши кодов с TTL 2 минуты) и desktop-OAuth: `GET /api/v1/auth/twitch?client=desktop&redirect_uri=http://127.0.0.1:<port>/callback` (строгая проверка loopback), callback редиректит в приложение с одноразовым кодом, `POST /api/v1/auth/desktop/exchange` обменивает его на Bearer-токен desktop-сессии (`sessions.client_kind='desktop'`). `AuthUser` теперь принимает cookie или `Authorization: Bearer` и хранит `client_kind`. Реализован relay WebSocket `GET /api/v1/relay/ws`: только desktop-сессия, снимок карт (до 12, валидация Луна/банка/полей) хранится исключительно в RAM (`RelayStore`), heartbeat 20 с, TTL 60 с, одно активное соединение на пользователя (новое вытесняет старое), лимит сообщения 16 КБ, rate limit подключений/обновлений, аудит `relay.connect` без номеров карт. Публичная страница в `app_only` берёт карты из свежего снимка, иначе `online: false`. A → B при наличии карт теперь требует, чтобы приложение прислало снимок, совпадающий с картами в БД; после этого карты удаляются из `payment_methods` (аудит с `deleted_cards`). B → A: `POST /api/v1/me/payment-methods/import` (только desktop Bearer) валидирует карты, импортирует их, переключает режим на `server`, очищает RAM-снимок. `GET /api/v1/me/storage-mode` и ЛК показывают `app_online`/`can_switch_to_app_only`; вкладка «Безопасность» обновляет статус и блокирует перенос без синхронизированного приложения. Документация API обновлена. Проверка - через CI/деплой после пуша.

- **2026-12-16 22:35 MSK - решения по режимам хранения карт:** в офлайне на сервере ничего не храним (ни банк, ни last4), подписку на появление стримера не делаем, смешанный режим не делаем. Зафиксировано в [docs/07-CARD-STORAGE-MODES.md](docs/07-CARD-STORAGE-MODES.md), раздел 7.

---

## 2026-12-17 - Убраны подсказка мин. суммы и ориентир суммы; добавлено удаление аккаунта

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:** по запросу пользователя убраны поля «Мин. сумма-подсказка (₽)» и «Сумма-ориентир» / «Быстрые суммы» с сайта и из API, добавлена кнопка полного удаления аккаунта. Также исправлены замечания `cargo fmt` из CI run `49914620216` по десктопному Rust-коду.
- **Почему и зачем:** подсказки и пресеты сумм не нужны на сайте; пользователь должен иметь возможность самостоятельно удалить аккаунт и все связанные данные.
- **Итог / важные детали:**
  - Удалены `min_amount_hint` и `preset_amounts_json` из `donation_pages`: миграция `0004_drop_amount_hints.sql`; убраны из `GET /api/v1/me`, `PUT /api/v1/me/page`, `GET /api/v1/public/pages/{slug}`, типов фронтенда, формы настроек страницы в ЛК, публичной страницы `/u/[slug]` (включая блок «Ориентир суммы» и кнопки быстрых сумм) и desktop-клиента. Параметр `a` в `#hash`/QR больше не формируется и не читается.
  - Добавлен `DELETE /api/v1/me` (Auth): каскадно удаляет пользователя и связанные записи (`sessions`, `payment_methods`, `donation_pages`, `audit_logs`, `oauth_accounts`, `desktop_auth_codes`), отключает relay-соединение пользователя (`RelayStore::disconnect_user`), очищает cookie сессии; rate limit `write:<ip>`, 60 запросов/мин.
  - В ЛК (`/dashboard`, вкладка «Безопасность») добавлен блок «Удаление аккаунта» с подтверждением и вызовом `DELETE /api/v1/me`.
  - Исправлено форматирование `cargo fmt` в `apps/desktop/src-tauri/src/{api_client,auth,local_db,relay_client,sync}.rs`; добавлен unit-тест relay на отключение пользователя.
  - Обновлены `docs/06-DATABASE-AND-API.md`, `docs/02-SECURITY-PRIVACY.md`.
  - Исправления по итогам CI: `use tauri::Manager` в `apps/desktop/src-tauri/src/main.rs` (ошибка компиляции `E0599`), форматирование маршрута `DELETE /api/v1/me`, clippy-замечания в `relay_client.rs` и `local_db.rs`.
  - **Проверка:** код в `7337d65`; CI run `49990742565` завершён успешно (Detect, Rust fmt/clippy/tests Linux, Next.js lint/build, Windows Desktop tests/clippy + Tauri build/artifacts). Деплой `26df7b5` (run `49989072942`) успешен. В продакшене `https://di.mjkey.ru`: `/api/v1/health` → `200`, `DELETE /api/v1/me` без авторизации → `401`, `/dashboard` и `/u/mjkey` → `200`, публичная страница `/api/v1/public/pages/mjkey` → `200` без полей `min_amount_hint`/`preset_amounts_json`; в `didonate-db-1` применена миграция `4 drop amount hints`, колонки `min_amount_hint` и `preset_amounts_json` удалены из `donation_pages`.
  - В `ROADMAP.md` отмечены выполненными пункты 1.5.3, 1.5.4 и 2.1–2.2 (десктопный Rust-код и артефакты Windows собраны в CI; ручная проверка входа через Twitch и relay с реальной сессией - после установки артефакта).

---

## 2026-12-17 - Исправлена ошибка relay `HTTP error: 400 Bad Request`

- **Симптом:** десктопное приложение не подключалось к relay: `Ошибка подключения к relay: HTTP error: 400 Bad Request`, бесконечные переподключения.
- **Причина:** в продакшен-конфиге nginx для `location /api/` не пробрасывались заголовки `Upgrade` и `Connection`, поэтому WebSocket-апгрейд до `/api/v1/relay/ws` не доходил до API (Axum отвечал 400 на отсутствие upgrade-заголовков). В репозитории `infra/nginx/di.mjkey.ru.conf` было то же самое.
- **Исправление:** в `infra/nginx/di.mjkey.ru.conf` и на сервере `mysite` (`/etc/nginx/sites-available/di.mjkey.ru`) в `location /api/` добавлены `proxy_set_header Upgrade $http_upgrade;` и `proxy_set_header Connection $connection_upgrade;`, `proxy_read_timeout` увеличен до `120s`; конфиг проверен `nginx -t`, nginx перезагружен.
- **Проверка:** с временной desktop-сессией рукопожатие `GET /api/v1/relay/ws` через `https://di.mjkey.ru` вернуло `HTTP/1.1 101 Switching Protocols` и первое кадр-сообщение сервера `{"type":"ready","heartbeat_secs":20,"ttl_secs":60}`; тестовая сессия удалена.

---

## 2026-12-17 - Завершение Фазы 2.3: локальный OBS-сервер (axum на 127.0.0.1:39110)

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - Создан модуль `apps/desktop/src-tauri/src/obs_server.rs` - встроенный axum-сервер на `127.0.0.1:39110`.
  - Реализована генерация 256-bit токена (hex) при первом запуске; токен сохраняется в Windows Credential Manager (`DiDonate:obs_widget_token`) через `secrets.rs`.
  - Защита от DNS Rebinding: проверка заголовка `Host` (строго `127.0.0.1:39110`) и `Origin` (строго `http://127.0.0.1:39110` или отсутствие Origin). Любой другой хост/ориджин → `403 Forbidden`.
  - Строгий CORS и security headers: `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cache-Control: no-store`.
  - Встроенный виджет AlertBox (`assets/widgets/alert.html`, `style.css`) раздаётся через `rust-embed`; при загрузке в OBS Browser Source (`http://127.0.0.1:39110/widgets/alert?token=...`) устанавливает WebSocket-соединение на `/api/v1/obs/ws?token=...` с авто-реконнектом.
  - WebSocket-хаб на `broadcast::channel(64)` - мгновенная рассылка событий донатов всем подключенным OBS Browser Source.
  - Добавлена Tauri-команда `obs_status` → возвращает URL виджета (`http://127.0.0.1:39110/widgets/alert?token=...`) и ошибку (если сервер не запустился).
  - Unit-тест `widget_and_websocket_enforce_access_and_forward_events` проверяет: доступ с правильным токеном/Host/Origin → 200/101, без токена/с чужим Host/Origin → 403, событие через `broadcast` приходит в WS.
  - Обновлён `Cargo.toml`: добавлены `rust-embed`, `tower-http` (cors/trace/fs), `tracing`.
  - CI run `50019970746` (commit `b345d08`) - все джобы зелёные (Detect, Rust fmt/clippy/tests Linux, Next.js lint/build, Windows Desktop tests/clippy + Tauri build/artifacts).
  - В `ROADMAP.md` отмечен пункт 2.3 как выполненный.

---

## 2026-12-17 - Завершение Фазы 2.4: движок алертов, история донатов, OBS UI и системный трей

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - `apps/desktop/src-tauri/src/local_db.rs`: добавлена структура `StoredDonation` и методы `insert_donation`, `list_donations`, `get_donation`, `update_donation_alert_status` + unit-тест `donations_roundtrip`.
  - `apps/desktop/src-tauri/src/alert_engine.rs`: очередь переведена на FIFO (`VecDeque`), добавлено автозавершение показа алертов по таймеру (`DEFAULT_ALERT_DURATION = 8с`) с обновлением статусов в `SQLCipher` (`queued` → `showing` → `shown` / `skipped`), исправлена кодировка fallback-имени (`"Аноним"`), добавлены команды `donations_list` и `alert_replay_donation`, разделено создание и запуск (`start()`) для безопасной инициализации до старта Tauri runtime, добавлены тесты `queue_fifo_auto_advance_and_skip` и `queue_pause_and_resume`.
  - `apps/desktop/src-tauri/assets/widgets/alert.html`: добавлена обработка события `skip` и длительности `duration_ms` из payload.
  - `apps/desktop/src-tauri/Cargo.toml` и `main.rs`: подключена фича `tray-icon` и системный трей Windows («Открыть DiDonate», «Пауза алертов» / «Возобновить алерты», «Выход», сворачивание в трей при закрытии окна).
  - `apps/desktop/src/App.tsx`: реализована вкладка «OBS и Алерты» (статус OBS-сервера, маскировка/копирование URL с токеном, управление очередью алертов, форма «Тестовый донат», лента истории донатов с повтором).
  - В `ROADMAP.md` отмечен пункт 2.4 как выполненный (Фаза 2 завершена полностью).

---

## 2026-12-17 - Реализация Фазы 3: банковский мониторинг, Stream-Safe WebView2 и адаптеры банков

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - `crates/bank-adapters`:
    - Добавлены `adapters.rs`, `scripts.rs` и анонимизированные фикстуры (`fixtures/tbank_operations.json`, `sber_operations.json`, `alfa_operations.json`, `generic_dom.json`).
    - Реализованы парсеры Приоритета 1 (`parse_tbank_json`, `parse_sber_json`, `parse_alfa_json`), универсальный эвристический DOM-парсер `parse_generic_dom`, проверка входа/истечения сессии (`is_login_or_expired_url`), строгий HTTPS allowlist (`is_url_allowed`) и генератор двухконтурного JS-скрипта (`build_observer_script`: пассивный `fetch`/`XHR` перехват + `MutationObserver` + мягкий опрос 15–30с ± 4с + CSS-блюр).
    - Реализованы режимы фильтрации `DetectionMode::Strict` и `DetectionMode::StreamMode` (`evaluate_transaction`) и покрыты unit-тестами.
  - `apps/desktop/src-tauri/src/security.rs` + `Cargo.toml`:
    - Добавлена WinAPI-защита `SetWindowDisplayAffinity(..., WDA_EXCLUDEFROMCAPTURE)` с диагностикой в UI (`DisplayAffinityStatus`) и журнал сетевых переходов `NetworkAuditLog` (`security_network_log`).
  - `apps/desktop/src-tauri/src/local_db.rs`:
    - Добавлены `mark_transaction_seen`, атомарная вставка в `seen_transactions` + `donations` (`record_bank_donation_atomic`), `count_seen_transactions`, константа `CACHE_BANK_FILTER` и тест `atomic_bank_donation_dedup`.
  - `apps/desktop/src-tauri/src/bank_manager.rs` + `main.rs`:
    - Реализован `BankManager` с изолированным `data_directory` для каждого банка (`%LOCALAPPDATA%\DiDonate\webview-profiles\<bank>\`), строгим `on_navigation`, `BaselineSync`, дедупликацией и IPC-командами (`banks_get_status`, `bank_open`, `bank_toggle_visibility`, `bank_toggle_blur`, `bank_complete_baseline`, `bank_close_and_clear`, `bank_set_filter`, `bank_ingest_*`, `bank_report_session_expired`).
  - `apps/desktop/src/App.tsx`:
    - Реализована вкладка «Мониторинг банков» (переключатель `Strict`/`Stream-mode`, диапазон сумм, пауза мониторинга, управление изолированными окнами банков, статусы `WDA_EXCLUDEFROMCAPTURE` и CSS-блюра).
  - В `ROADMAP.md` отмечены пункты `3.1`–`3.4`.

---

## 2026-12-17 - Реализация Фазы 4: конструктор AlertBox, TTS, Goals/Stats/Ticker, модерация и хоткеи

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - `apps/desktop/src-tauri/src/tts.rs`: подсистема озвучки (Windows SAPI/OneCore по умолчанию + конфиг `local_onnx`/`byok_http`, анти-спам `sanitize_tts_text` - замена URL на `ссылка` и сжатие повторов, задержка старта, `tts_stop`/`tts_test`, 2 unit-теста).
  - `apps/desktop/src-tauri/src/moderation.rs` + `local_db.rs`: правила модерации (`stop_word` mask/block, `blocked_nick`), режим премодерации (`approve`/`hide_text`/`reject`), 2 unit-теста.
  - `apps/desktop/src-tauri/src/widgets.rs`: конструктор вариаций AlertBox с приоритетами (`exact_amount` → `amount_range` → `first_of_stream` → `bank` → `default`), безопасный рендер кастомного HTML с `escape_html`, локальная медиа-библиотека `%LOCALAPPDATA%\DiDonate\media\` (PNG/GIF/WebP/WebM/MP4/MP3/WAV/OGG + защита от path traversal), цели сбора `DonationGoal`, статистика `StatsSummary` и экспорт StreamLabels `.txt` в `%LOCALAPPDATA%\DiDonate\exports\`, 3 unit-теста.
  - `apps/desktop/src-tauri/src/obs_server.rs` и `assets/widgets/{alert,goal,stats,ticker}.html`: раздача всех 4 OBS-виджетов, локальных медиа `/media/{file_id}` и `/api/v1/obs/snapshot` с токен-авторизацией и проверкой `Host`/`Origin`.
  - `apps/desktop/src-tauri/src/hotkeys.rs`, `alert_engine.rs`, `bank_manager.rs`, `main.rs`: глобальные хоткеи Windows (`Ctrl+Alt+S`, `Ctrl+Alt+T`, `Ctrl+Alt+P`), подбор вариаций, запуск TTS, обновление целей/StreamLabels и применение модерации.
  - `apps/desktop/src/App.tsx`: подвкладки в разделе «OBS и Алерты» («Сервер и очередь», «Конструктор AlertBox и медиа», «Цели и StreamLabels», «TTS и Модерация»).
  - В `ROADMAP.md` отмечены пункты `4.1`–`4.4`.

---

## 2026-12-17 - Реализация Фазы 5: DonationAlerts API, HMAC Webhooks, Twitch Chat, локальный API и очередь доставок

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - `crates/integrations`:
    - `donationalerts.rs`: `DonationAlertsForwarder` (`POST /api/v1/custom_alert`), `build_da_oauth_url` (scope `oauth-custom_alert-store`), `render_template`.
    - `webhook.rs`: `WebhookForwarder` + чистая реализация `compute_hmac_sha256_hex` (`X-DiDonate-Signature: sha256=...`, проверено на RFC 4231 test vector).
    - `twitch_chat.rs`: `TwitchChatForwarder` (`POST https://api.twitch.tv/helix/chat/messages`).
    - `future.rs`: заглушки `DonatePayForwarder`, `StreamElementsForwarder`, `ObsWebSocketForwarder` для v1.1+.
    - `lib.rs`: `next_retry_delay_secs` (`5 → 15 → 60 → 300`), unit-тесты.
  - `apps/desktop/src-tauri/src/local_db.rs`: методы `integrations` и `forward_deliveries` (`enqueue_forward_deliveries`, `list_due_forward_deliveries`, `mark_delivery_delivered`, `mark_delivery_failed`, `list_recent_deliveries`, тест `integrations_and_deliveries_roundtrip`).
  - `apps/desktop/src-tauri/src/forwarder.rs` + `secrets.rs`: персистентный воркер с экспоненциальным backoff и хранением секретов в Windows Credential Manager, Tauri-команды `integrations_get_state`, `integration_save_*`, `integration_test_forward`.
  - `apps/desktop/src-tauri/src/obs_server.rs`: поддержка `Authorization: Bearer <token>`, эндпоинты `/api/v1/donations`, `/api/v1/stats`, `/api/v1/goals`, `/api/v1/events/ws`.
  - `apps/desktop/src/App.tsx`: вкладка «DonationAlerts и API» с честной подсказкой про `custom_alert`, формами DA/Webhook/Twitch Chat, документацией локального API и логом `forward_deliveries`.
  - В `ROADMAP.md` отмечены пункты `5.1`–`5.4`.

---

## 2026-12-17 - Завершение Фазы 6: Монитор сети, Мастер запуска, аудит безопасности, бэкапы и релизный конвейер

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - `apps/desktop/src/App.tsx` и `main.rs`: добавлена вкладка «Безопасность и Мастер» (3-шаговый Onboarding с проверкой OBS/тестовым алертом и «Монитор сетевых подключений» на базе `security_network_log`).
  - `apps/desktop/src-tauri/src/obs_server.rs`: добавлены тесты на защиту от path traversal `/media/..%2Fsecret.png` и отклонение неверного Bearer-токена.
  - `docs/08-SECURITY-AUDIT-CHECKLIST.md`: зафиксирован чек-лист внутреннего аудита безопасности `v1.0`.
  - `infra/scripts/backup-postgres.sh`, `infra/scripts/rotate-sessions.sh`, `infra/README.md`: добавлены скрипты ежедневного бэкапа PostgreSQL (с хранением 14 дней) и очистки истёкших сессий/OAuth-токенов.
  - `.github/workflows/release.yml` и `docs/USER-GUIDE.md`: добавлен release workflow для Windows (`NSIS`/`MSI` по тегам `v*`) и руководство пользователя (включая настройку OBS, банков и рекомендации по 115-ФЗ).
  - В `ROADMAP.md` отмечены пункты `6.1`–`6.4` (все фазы `0`–`6` полностью реализованы).
  - **Проверка CI и деплоя:** CI run `50105490333` (коммит `56cbc36`) полностью зелёный (`Detect`, `Rust Format, Clippy & Tests (Linux)`, `Next.js Lint & Build`, `Windows Desktop Build & Artifacts` → `didonate-desktop-windows-56cbc36cbd99cca85085af5d55f0d96ea4c0020d`); `Deploy to di.mjkey.ru` (run `50101690092`) успешен.

---

## 2026-12-17 - Визуальный редизайн (Персик × Маджента × Фиолет), очистка UX, F.A.Q. и фирменная иконка

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - **Фирменная иконка (`apps/desktop/src-tauri/icons/*`, `apps/desktop/src/assets/logo.png`, `apps/web/public/logo.png`, `apps/web/src/app/{icon.png,apple-icon.png,favicon.ico}`):** сгенерирован и подготовлен логотип во всех требуемых размерах (32×32, 128×128, 256×256, 512×512 и мультиразмерный `.ico`): сверху банковская карта в палитре персик–маджента–фиолет, посередине двусторонние стрелки перевода, снизу пиксельный смайлик Пепеги (Pepo).
  - **Редизайн сайта (`apps/web`):** оформлена единая тёмная палитра (глубокий сливовый обсидиан `#08060F` + акценты персик `#FF9A76`, маджента `#F43F8E`, фиолет `#8B5CF6`). Добавлены интерактивные живые обои (`InteractiveWallpaper.tsx`: плавная аврора, частицы со связями и реакцией на курсор и клик, с учётом `prefers-reduced-motion`), 3D-витрина карты на главной (`HeroCardShowcase.tsx`), `SpotlightCard.tsx`, единая навигация `SiteHeader` / `SiteFooter`, а также переработаны `/dashboard`, `/onboarding/storage` и публичная страница `/u/[slug]`.
  - **Страница F.A.Q. (`apps/web/src/app/faq/page.tsx`, `FaqAccordion.tsx`):** добавлен интерактивный раздел с фильтрами по темам и наглядной таблицей данных: разъяснено развёртывание на собственном сервере/домене, перечень хранимых на сервере и локально на ПК данных, а также принципы безопасности мониторинга банковских сайтов (режим только чтения, изолированные сессии WebView2, фильтр официальных доменов, скрытие окон от захвата в OBS).
  - **Очистка UX и текстов (`apps/web`, `apps/desktop`, `crates/donate-core`, `apps/api`):** убраны пугающие формулировки про утечки/компрометацию и упоминания «проверки Луна» в пользовательских ошибках (заменены на спокойную просьбу проверить точность номера карты); в десктопном клиенте удалены лишняя вкладка отладки ядра, кнопка ручной проверки отпечатка карт и технические плашки «Фаза X», а локальный API и сетевой лог убраны под аккуратные раскрывающиеся секции.
  - **Редизайн десктопного приложения (`apps/desktop/src/{styles.css,App.tsx}`):** клиент приведён к той же цветовой гамме персик–маджента–фиолет, но в более сдержанном и быстром виде без тяжёлой фоновой анимации.
  - **Проверка CI и деплоя:** CI run `50113960910` (`2417b7b`) полностью зелёный (включая `didonate-desktop-windows-2417b7b8d92b007bdf083df974965b92d7a60d05`), `Deploy to di.mjkey.ru` (`50112578464`) успешен.

---

## 2026-12-17 - Новый README.md с бейджами и флаг запуска `-dev` в приложении

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - **`README.md`:** полностью обновлён - добавлены логотип, live-бейджи GitHub Actions (`CI & Build`, `Deploy`), статуса сайта, стека и лицензии, Mermaid-диаграмма потока доната, таблицы возможностей и модулей, инструкции быстрого старта, запуска на своём сервере и параметров `-dev` / `DIDONATE_API_URL`.
  - **Режим `-dev` в десктопном клиенте (`apps/desktop/src-tauri/src/{main,security,bank_manager,obs_server,sync}.rs`, `apps/desktop/src/App.tsx`):** добавлен параметр запуска `-dev` / `--dev` (и переменная `DIDONATE_DEV=1`), отключающий защиту окон банков от захвата экрана (`SetWindowDisplayAffinity`), авторазмытие баланса по умолчанию, ограничение доменов/`http://` для банков, строгую контрольную проверку тестовых номеров карт и авторизацию токеном на локальном OBS-сервере, с индикацией `DEV · запись` в UI и заголовках окон.

---

## 2026-12-17 - Редизайн по правилам Hallmark и Impeccable (`DESIGN.md`)

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - **`DESIGN.md`:** зафиксирована единая система токенов «Broadcast Desk / Studio Hardware» на основе дисциплин Hallmark и Impeccable (тёплый фон `#121014`, поверхности `#1A171E` / `#221E28`, волосяные границы `#2E2836`, персиковый акцент `#F28B66` с высококонтрастным текстом `#181214`, без градиентного текста, неоновых теней и glassmorphism-размытия).
  - **`apps/web`:** удалены избыточные декоративные компоненты (`InteractiveWallpaper`, `SpotlightCard`, `HeroCardShowcase`), добавлен тихий студийный свет (`StudioAmbient.tsx`) и кириллические шрифты `Onest`, `Golos Text`, `JetBrains Mono` (`next/font/google`). На главную в Hero вынесен рабочий конструктор комментария, а преимущества и шаги оформлены через чёткие табличные и текстовые ритмы. Обновлены `/faq`, `/dashboard`, `/onboarding/storage` и `/u/[slug]`.
  - **`apps/desktop`:** стили (`styles.css`) и кнопки (`App.tsx`) выровнены по тем же `:root`-токенам без градиентных кнопок и декоративных стрелок, плюс исправлено форматирование в `bank_manager.rs`.
  - **Проверка CI и деплоя:** CI run `50117491256` (`3c4037e`) полностью зелёный (`didonate-desktop-windows-3c4037e34239aefe7a481aa8dc060f98e1b71bb4`), `Deploy to di.mjkey.ru` (`50117491048`) успешен.

---

## 2026-12-17 — Свежая светлая тема (Porcelain Studio) и круглое меню в левом верхнем углу

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - **`FloatingOrbNav.tsx` и `HeaderAuthButton.tsx`:** вместо классической верхней шапки (`SiteHeader.tsx`) создано уникальное фиксированное меню в левом верхнем углу: круглый значок с логотипом (по клику сворачивает и разворачивает меню, закрывается также по `Escape`, на мобильных аккуратно скроллится по горизонтали) и горизонтальный ряд круглых кнопок (`Главная`, `F.A.Q.`, `Скачать`, `GitHub` и вход через Twitch).
  - **Свежая светлая палитра (`DESIGN.md`, `apps/web/src/app/{globals.css,layout.tsx}`, `StudioAmbient.tsx`):** проект переведён на светлую студийную тему Porcelain Studio (`#f7f7fa` фон, `#ffffff` карточки, `#16141e` глубокий чернильный текст и контрастные блоки, `#e64e32` кораллово-персиковый акцент и `#0d9668` мятный статус).
  - **Обновление страниц (`page.tsx`, `faq/page.tsx`, `dashboard/page.tsx`, `onboarding/storage/page.tsx`, `DonatePageClient.tsx`, `DashboardClient.tsx`, `SiteFooter.tsx`, `apps/desktop/src/styles.css`):** добавлен верхний отступ под круглое меню, улучшена контрастность кнопок и форм на светлых поверхностях, а коралловый акцент синхронизирован в десктопном клиенте.
  - **Возврат к тёмной теме (`#0f0e13` / `#181620` / `#f47153`):** по уточнению пользователя сайт возвращён в тёмную палитру (`FloatingOrbNav`).
  - **Центрированная шапка без лого (`FloatingOrbNav.tsx`, `page.tsx`):** меню навигации размещено по центру сверху без кружка с иконкой, а логотип `/logo.png` с названием `DiDonate` перенесён в главный экран (Hero).
  - **Адаптация под телефон (`apps/web`):**
    - `FloatingOrbNav.tsx` и `HeaderAuthButton.tsx`: добавлен отдельный компактный мобильный режим (`< 640px`) без горизонтальной прокрутки с кнопками «Главная», «F.A.Q.», выпадающим меню («Меню» -> «Главная», «F.A.Q.», «Скачать для Windows», «GitHub», закрывается по `Escape` и клику) и короткими метками авторизации («Войти» / «Кабинет»).
    - `globals.css`: добавлены `touch-action: manipulation` и `-webkit-tap-highlight-color: transparent`.
    - `page.tsx`, `CommentDemo.tsx`, `faq/page.tsx`, `FaqAccordion.tsx`, `SiteFooter.tsx`, `StorageModeChooser.tsx`, `onboarding/storage/page.tsx`, `DashboardClient.tsx`, `DonatePageClient.tsx`: настроены мобильные отступы (`px-4`, `pt-20`), `text-base sm:text-sm` на полях ввода/выбора (без авто-зума в iOS Safari), стекинг кнопок `w-full sm:w-auto`, `min-w-0` и `break-all` для номеров карт и префикса `/u/slug`, адаптивный QR-блок `h-48 w-48 sm:h-56 sm:w-56`.

---

## 2026-12-17 — Поддержка сертификатов Минцифры РФ (`Russian Trusted Root CA`) в Windows-клиенте

- **Когда делали:** 2026-12-17 (UTC+3)
- **Что делали:**
  - **`apps/desktop/src-tauri/certs/`:** добавлены официальные сертификаты НУЦ Минцифры (`Russian_Trusted_Root_CA.cer`, `Russian_Trusted_Sub_CA.cer`, `Russian_Trusted_Sub_CA_2024.cer`), скачанные с `gu-st.ru`.
  - **`apps/desktop/src-tauri/src/russian_ca.rs`:**
    - Встроена криптографическая проверка цепочки через `rustls-webpki` (`verify_chain_against_russian_root`): в окнах банков WebView2 (`attach_webview2_cert_handler` через `ServerCertificateErrorDetected`) ошибка `ERR_CERT_AUTHORITY_INVALID` автоматически пропускается **только** если цепочка подписана официальным `Russian Trusted Root CA`, совпадает с доменом и не истекла (с юнит-тестами на реальной цепочке `*.online.sberbank.ru`).
    - Добавлены Tauri-команды `certs_get_russian_ca_status` (проверка по SHA-1 отпечаткам через `certutil -user -store` / `-store`) и `certs_install_russian_ca` (установка Root + Sub + Sub 2024 в хранилище текущего пользователя Windows с системным подтверждением).
  - **`apps/desktop/src-tauri/src/bank_manager.rs` и `main.rs`:** окно банка теперь инициализируется на `about:blank` с подключением обработчика сертификатов до первого перехода на URL банка, чтобы не было гонки при старте.
  - **`apps/desktop/src/App.tsx`:** во вкладке «Мониторинг банков» добавлена карточка статуса сертификатов Минцифры с кнопкой «Установить в Windows» и ссылкой на `https://www.gosuslugi.ru/crt`.
  - **Фикс белого экрана Т-Банка и поддоменов для «Другой банк» (`russian_ca.rs`, `bank_manager.rs`, `crates/donate-core/src/banks.rs`, `crates/bank-adapters/src/lib.rs`):**
    - В `attach_webview2_cert_handler` убрана лишняя фильтрация `is_url_allowed` по URL подзапроса (чтобы CDN-скрипты и ассеты Т-Банка на `*.cdn-tinkoff.ru` с сертификатом Минцифры не блокировались и не давали белый экран), оставлена строгая криптографическая проверка по `Russian Trusted Root CA`.
    - В `donate-core` расширены белые списки CDN/SSO-доменов (`*.cdn-tinkoff.ru`, `*.t-static.ru`, `*.sber.ru`, `*.sbrf.ru`, `pay.yandex.ru`, `id.yandex.ru`, `*.yandex.ru`).
    - Для `BankCode::Custom` добавлено автоматическое добавление `https://` при вводе домена без схемы и разрешение поддоменов того же корневого домена (`registrable_domain`, например `bank.yandex.ru` -> `passport.yandex.ru`).
  - **DevTools для окон мониторинга банков (`apps/desktop/src-tauri/Cargo.toml`, `bank_manager.rs`, `main.rs`, `App.tsx`):** добавлена фича Tauri `devtools` (работает в release-сборке), `.devtools(true)` при открытии окна банка, Tauri-команда `bank_toggle_devtools` и кнопка **DevTools** для каждого открытого окна во вкладке «Мониторинг банков».








