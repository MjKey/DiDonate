# STRUCTURE.md — Структура монорепозитория DiDonate

Проект организован как единый монорепозиторий в `S:\AICore\DiDonate\` с разделением на серверную веб-платформу, десктопное приложение на Rust и переиспользуемые Rust-крейты.

---

## 1. Текущее дерево каталогов

```text
S:\AICore\DiDonate\
├── .github/
│   └── workflows/
│       ├── ci.yml                     # CI: проверки Rust/Next.js и сборка Windows-артефактов
│       └── deploy.yml                 # CD: публикация образов в GHCR и деплой на di.mjkey.ru
├── .gitignore
├── AGENTS.md                          # Правила проекта (CI-only, деплой на di.mjkey.ru, стек)
├── README.md                          # Общее описание проекта и навигация по документам
├── STRUCTURE.md                       # Карта файлов, модулей и потоков данных (этот файл)
├── ROADMAP.md                         # Поэтапный план разработки (Фазы 0–6) и критерии готовности
├── notes.md                           # Журнал работ и архитектурных решений (по правилам S:\AICore)
│
├── docs/                              # Подробные технические спецификации
│   ├── 01-ARCHITECTURE.md             # Системная архитектура, Trust Boundaries, выбор стека
│   ├── 02-SECURITY-PRIVACY.md         # Модель угроз, Zero-Knowledge, Stream-Safe и 115-ФЗ
│   ├── 03-WEB-AND-QR-SPEC.md          # Сайт, Twitch OAuth, форма доната, QR (#hash) и Mobile Copy Mode
│   ├── 04-DESKTOP-AND-BANKS.md        # Tauri v2, WebView2-мониторинг банков, парсинг и дедупликация
│   ├── 05-WIDGETS-AND-INTEGRATIONS.md # OBS-виджеты (уровень DA), TTS, модерация и API интеграций
│   └── 06-DATABASE-AND-API.md         # Схемы БД (PostgreSQL + SQLCipher), REST, Tauri IPC, WS
│
├── apps/
│   ├── api/                           # Backend сайта (Rust: axum + sqlx + PostgreSQL)
│   │   ├── README.md
│   │   ├── migrations/                # SQL-миграции PostgreSQL
│   │   └── src/                       # Планируется: auth, routes, db, config, security
│   │
│   ├── web/                           # Frontend сайта (Next.js App Router + TypeScript + Tailwind)
│   │   ├── README.md
│   │   ├── public/                    # Статические ассеты, иконки банков
│   │   └── src/                       # Планируется: app/, components/, lib/qr, lib/comment
│   │
│   └── desktop/                       # Десктоп-приложение стримера (Tauri v2 + React/TS)
│       ├── README.md
│       ├── src-tauri/src/             # Планируется: auth, db, bank_manager, obs_server, tts, tray, security
│       ├── src/                       # UI приложения управления (дашборд, банки, конструктор виджетов)
│       └── widgets/                   # Встраиваемые (rust-embed) HTML/CSS/JS шаблоны для OBS Browser Source
│
├── crates/
│   ├── donate-core/                   # Общее ядро: банки, Luhn, форматтер/парсер комментариев, DTO
│   │   ├── README.md
│   │   └── src/
│   │
│   ├── bank-adapters/                 # Контракты адаптеров банков, Allowlist доменов, дедупликация
│   │   ├── README.md
│   │   ├── src/
│   │   ├── scripts/                   # Изолированные read-only JS-наблюдатели (XHR/DOM)
│   │   └── fixtures/                  # Анонимизированные JSON/HTML дампы для автотестов парсеров
│   │
│   └── integrations/                  # DonationForwarder: DonationAlerts API, Webhooks, Twitch Chat
│       ├── README.md
│       └── src/
│
└── infra/                             # Инфраструктура и деплой на ssh mysite (di.mjkey.ru)
    ├── README.md
    ├── .env.example                   # Шаблон переменных окружения для продакшена
    ├── docker-compose.prod.yml        # Продакшен стек (postgres + api + web) в /opt/didonate
    ├── nginx/
    │   └── di.mjkey.ru.conf           # Конфиг nginx + TLS для поддомена di.mjkey.ru
    └── placeholder/
        └── index.html                 # Стартовая страница статуса на di.mjkey.ru
```

---

## 2. Планируемая структура модулей (при старте разработки)

### `apps/api/src/` (Серверный API)
- `main.rs` — точка входа, TLS/HTTP запуск, graceful shutdown, tracing без утечки PII.
- `config.rs` — загрузка переменных окружения.
- `auth/twitch.rs` — Twitch OAuth 2.0 (Authorization Code + PKCE + CSRF `state`).
- `auth/session.rs` — генерация и проверка HttpOnly-сессий и desktop bearer-токенов.
- `routes/public.rs` — `GET /api/v1/public/pages/:slug`, `GET /api/v1/banks`.
- `routes/cabinet.rs` — CRUD профиля, настроек донат-страницы и карт (`payment_methods`).
- `middleware/` — rate limiting, security headers, CORS.

### `apps/desktop/src-tauri/src/` (Rust-ядро десктопа)
- `auth.rs` — Twitch OAuth через системный браузер + локальный loopback HTTP callback (`127.0.0.1:<ephemeral>`).
- `db.rs` — работа с локальной SQLite/SQLCipher БД, миграции, хранение ключа в Windows Credential Manager.
- `security.rs` — WinAPI `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, контроль доменов, аудит сетевых вызовов.
- `bank_manager.rs` — управление окнами/профилями `WebView2` для каждого банка, инжект read-only скриптов, `BaselineSync`.
- `alert_engine.rs` — нормализация событий, дедупликация, модерация, очередь алертов (`AlertQueue`).
- `obs_server.rs` — встроенный `axum` HTTP + WebSocket сервер на `127.0.0.1:<port>` с защитой от DNS Rebinding.
- `tts.rs` — движок озвучки (Windows OneCore/SAPI + локальный ONNX + опционально BYOK).
- `forwarder.rs` — запуск `crates/integrations` с локальной очередью ретраев.
- `tray.rs` / `hotkeys.rs` — системный трей Windows и глобальные горячие клавиши.

---

## 3. Границы данных (Data Flow Boundaries)

| Данные | Веб-сервер (`apps/api`) | Браузер донатера (`apps/web`) | ПК стримера (`apps/desktop`) |
| :--- | :--- | :--- | :--- |
| Twitch ID / логин / аватар | Хранится в PostgreSQL | Только публичное отображение | Кэшируется локально |
| Номера карт (только 16 цифр) и имя получателя (опц.) | Хранится в PostgreSQL | Отображается на странице доната | Сверка хэша + конфиг |
| Ник и текст сообщения донатера | **НЕ передаётся и НЕ хранится** | Передаётся в QR через `#hash` | Парсится из банка локально |
| Суммы донатов и статистика стрима | **НЕ передаётся и НЕ хранится** | Опциональная подсказка на клиенте | Зашифрованная локальная SQLite |
| Логин/пароль/cookies/баланс банка | **НИКОГДА не покидают ПК** | Отсутствуют | Изолированный WebView2 профиль |
| Секреты DonationAlerts / Webhooks | **НЕ хранятся на сервере** | Отсутствуют | Windows Credential Manager |

---

## 4. Локальные пути хранения на Windows (Desktop Runtime)

В процессе работы десктопное приложение хранит все пользовательские данные локально в `%LOCALAPPDATA%\DiDonate\`:
- `data\didonate.db` — зашифрованная SQLite/SQLCipher база (история донатов, виджеты, цели, правила модерации, очередь доставки).
- `webview-profiles\<bank_code>\` — полностью изолированные каталоги профилей WebView2 для каждого банка (cookies, IndexedDB).
- `media\` — пользовательские изображения, видео и звуки для OBS-алертов.
- `exports\` — текстовые файлы `StreamLabels` (последний донат, топ за стрим, сумма сбора) для OBS Text GDI+.
- `logs\` — диагностические логи без чувствительных данных (запрещено логировать токены, номера карт целиком, балансы и сырые ответы банков).
- Ключ шифрования БД и OAuth-токены внешних сервисов (DonationAlerts, Webhook HMAC secrets) хранятся в **Windows Credential Manager** (DPAPI).
