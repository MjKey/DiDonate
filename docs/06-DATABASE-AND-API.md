# 06 — Схемы баз данных и контракты API

## 1. База данных сервера (`apps/api` — PostgreSQL)

На сервере хранятся **только** профили стримеров, настройки публичных страниц и номера карт для показа донатерам.

### Таблицы

1. **`users`**
   - `id` (`UUID PRIMARY KEY`)
   - `twitch_user_id` (`TEXT UNIQUE NOT NULL`)
   - `twitch_login` (`TEXT NOT NULL`)
   - `display_name` (`TEXT NOT NULL`)
   - `avatar_url` (`TEXT`)
   - `slug` (`TEXT UNIQUE NOT NULL` — используется в `/u/<slug>`)
   - `created_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)
   - `updated_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)

2. **`oauth_accounts`** (задел под мульти-платформы: YouTube, VK Play Live, Kick)
   - `id` (`UUID PRIMARY KEY`)
   - `user_id` (`UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`)
   - `provider` (`TEXT NOT NULL` — `'twitch'`, ...)
   - `provider_user_id` (`TEXT NOT NULL`)
   - `created_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)
   - `UNIQUE(provider, provider_user_id)`

3. **`sessions`**
   - `id` (`UUID PRIMARY KEY`)
   - `user_id` (`UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`)
   - `token_hash` (`BYTEA UNIQUE NOT NULL` — SHA-256 от случайного токена)
   - `client_kind` (`TEXT NOT NULL` — `'web'` | `'desktop'`)
   - `expires_at` (`TIMESTAMPTZ NOT NULL`)
   - `created_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)

4. **`donation_pages`**
   - `user_id` (`UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE`)
   - `title` (`TEXT NOT NULL`)
   - `description` (`TEXT NOT NULL DEFAULT ''`)
   - `theme_json` (`JSONB NOT NULL` — цвета, фон, пресет темы)
   - `comment_prefix` (`TEXT NOT NULL DEFAULT 'Благотворительный донат [Подарок]'`)
   - `max_nick_len` (`SMALLINT NOT NULL DEFAULT 32`)
   - `max_msg_len` (`SMALLINT NOT NULL DEFAULT 150`)
   - `is_published` (`BOOLEAN NOT NULL DEFAULT true`)
   - `updated_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)

5. **`payment_methods`**
   - `id` (`UUID PRIMARY KEY`)
   - `user_id` (`UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`)
   - `bank_code` (`TEXT NOT NULL` — код из `donate-core`, например `'tbank'`, `'sber'`, `'custom'`)
   - `custom_bank_name` (`TEXT` — если `bank_code = 'custom'`)
   - `card_number` (`TEXT NOT NULL` — только 16–19 цифр, валидация Луна)
   - `recipient_name` (`TEXT` — опционально, Имя Фамилия / Имя Ф. для уточнения)
   - `is_enabled` (`BOOLEAN NOT NULL DEFAULT true`)
   - `sort_order` (`INTEGER NOT NULL DEFAULT 0`)
   - `created_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)
   - `updated_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)

6. **`audit_logs`**
   - `id` (`BIGSERIAL PRIMARY KEY`)
   - `user_id` (`UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`)
   - `action` (`TEXT NOT NULL` — `'payment_method.create'`, `'payment_method.update'`, `'payment_method.delete'`, `'session.revoke_all'`)
   - `meta_json` (`JSONB NOT NULL` — без полных номеров карт, только маска `****1234` и `bank_code`)
   - `created_at` (`TIMESTAMPTZ NOT NULL DEFAULT now()`)

---

## 2. Локальная база данных десктопа (`apps/desktop` — SQLite + SQLCipher)

Хранится только на ПК стримера в `%LOCALAPPDATA%\DiDonate\data\didonate.db` (шифрование AES-256).

### Таблицы

1. **`donations`**
   - `id` (`TEXT PRIMARY KEY` — UUIDv7)
   - `dedup_key` (`TEXT UNIQUE NOT NULL`)
   - `bank_code` (`TEXT NOT NULL`)
   - `external_tx_id` (`TEXT`)
   - `amount_minor` (`INTEGER NOT NULL` — сумма в копейках/центах, исключает ошибки float)
   - `currency` (`TEXT NOT NULL DEFAULT 'RUB'`)
   - `donor_name` (`TEXT`)
   - `message` (`TEXT`)
   - `raw_comment` (`TEXT NOT NULL DEFAULT ''`)
   - `is_anonymous` (`INTEGER NOT NULL DEFAULT 0`)
   - `is_test` (`INTEGER NOT NULL DEFAULT 0`)
   - `moderation_status` (`TEXT NOT NULL DEFAULT 'approved'` — `'pending'` | `'approved'` | `'text_hidden'` | `'rejected'`)
   - `alert_status` (`TEXT NOT NULL DEFAULT 'queued'` — `'queued'` | `'played'` | `'skipped'`)
   - `received_at` (`TEXT NOT NULL` — ISO-8601 UTC)
   - `created_at` (`TEXT NOT NULL`)

2. **`seen_transactions`**
   - `dedup_key` (`TEXT PRIMARY KEY`)
   - `bank_code` (`TEXT NOT NULL`)
   - `first_seen_at` (`TEXT NOT NULL`)
   - `is_baseline` (`INTEGER NOT NULL DEFAULT 0`)

3. **`widgets`**
   - `id` (`TEXT PRIMARY KEY`)
   - `widget_type` (`TEXT NOT NULL` — `'alert_box'` | `'goal'` | `'stats'` | `'ticker'`)
   - `name` (`TEXT NOT NULL`)
   - `config_json` (`TEXT NOT NULL`)
   - `is_enabled` (`INTEGER NOT NULL DEFAULT 1`)
   - `updated_at` (`TEXT NOT NULL`)

4. **`alert_variations`**
   - `id` (`TEXT PRIMARY KEY`)
   - `widget_id` (`TEXT NOT NULL REFERENCES widgets(id) ON DELETE CASCADE`)
   - `priority` (`INTEGER NOT NULL`)
   - `condition_type` (`TEXT NOT NULL` — `'default'` | `'exact_amount'` | `'min_amount'` | `'amount_range'` | `'bank'` | `'first_of_stream'`)
   - `condition_value_json` (`TEXT NOT NULL`)
   - `config_json` (`TEXT NOT NULL` — медиа, звук, длительность, раскладка, CSS, TTS-настройки)
   - `is_enabled` (`INTEGER NOT NULL DEFAULT 1`)

5. **`donation_goals`**
   - `id` (`TEXT PRIMARY KEY`)
   - `title` (`TEXT NOT NULL`)
   - `target_minor` (`INTEGER NOT NULL`)
   - `current_minor` (`INTEGER NOT NULL DEFAULT 0`)
   - `manual_offset_minor` (`INTEGER NOT NULL DEFAULT 0`)
   - `currency` (`TEXT NOT NULL DEFAULT 'RUB'`)
   - `starts_at` (`TEXT`)
   - `ends_at` (`TEXT`)
   - `style_json` (`TEXT NOT NULL`)
   - `is_active` (`INTEGER NOT NULL DEFAULT 1`)

6. **`integrations`**
   - `id` (`TEXT PRIMARY KEY`)
   - `provider` (`TEXT NOT NULL` — `'donationalerts'` | `'webhook'` | `'twitch_chat'`)
   - `is_enabled` (`INTEGER NOT NULL DEFAULT 0`)
   - `config_json` (`TEXT NOT NULL` — URL, шаблоны, опции; **без секретов!**)
   - `secret_ref` (`TEXT` — идентификатор записи в Windows Credential Manager)
   - `updated_at` (`TEXT NOT NULL`)

7. **`forward_deliveries`**
   - `id` (`TEXT PRIMARY KEY`)
   - `donation_id` (`TEXT NOT NULL REFERENCES donations(id) ON DELETE CASCADE`)
   - `integration_id` (`TEXT NOT NULL REFERENCES integrations(id) ON DELETE CASCADE`)
   - `status` (`TEXT NOT NULL` — `'pending'` | `'delivered'` | `'failed'`)
   - `attempts` (`INTEGER NOT NULL DEFAULT 0`)
   - `last_error` (`TEXT`)
   - `next_retry_at` (`TEXT`)
   - `delivered_at` (`TEXT`)

8. **`moderation_rules`**
   - `id` (`TEXT PRIMARY KEY`)
   - `rule_type` (`TEXT NOT NULL` — `'stop_word'` | `'blocked_nick'`)
   - `pattern` (`TEXT NOT NULL`)
   - `action` (`TEXT NOT NULL` — `'mask'` | `'hide_message'` | `'reject'`)
   - `is_enabled` (`INTEGER NOT NULL DEFAULT 1`)

---

## 3. Контракты API

### 3.1. Серверный REST API (`apps/api`)

| Метод и путь | Доступ | Описание |
| :--- | :--- | :--- |
| `GET /health` | Public | Проверка состояния сервиса и БД |
| `GET /api/v1/banks` | Public | Справочник поддерживаемых банков из `donate-core` |
| `GET /api/v1/public/pages/:slug` | Public | Публичный профиль, тема и активные карты для доната |
| `GET /api/v1/auth/twitch` | Public | Редирект на Twitch OAuth 2.0 (PKCE + `state`); для приложения `?client=desktop&redirect_uri=http://127.0.0.1:<port>/callback` |
| `GET /api/v1/auth/twitch/callback` | Public | Обмен кода, создание сессии (web cookie или одноразовый desktop-код) |
| `POST /api/v1/auth/desktop/exchange` | Public | Обмен одноразового кода на Bearer-токен desktop-сессии |
| `GET /api/v1/relay/ws` | Desktop Bearer | WebSocket relay снимка реквизитов (хранится только в RAM) |
| `POST /api/v1/auth/logout` | Auth | Завершение текущей сессии |
| `GET /api/v1/me` | Auth | Данные профиля, настройки страницы и список карт |
| `DELETE /api/v1/me` | Auth | Полное удаление аккаунта и связанных данных (каскадно, с очисткой cookie и отключением relay) |
| `GET /api/v1/me/storage-mode` | Auth | Текущий режим хранения карт и статус подключения приложения |
| `PUT /api/v1/me/storage-mode` | Auth | Смена режима хранения карт (A → B требует подтверждения из приложения) |
| `PUT /api/v1/me/page` | Auth | Обновление `slug`, описания, темы, префикса комментария и лимитов |
| `POST /api/v1/me/payment-methods` | Auth | Добавление карты (с проверкой Луна и записью в `audit_logs`) |
| `POST /api/v1/me/payment-methods/import` | Desktop Bearer | Импорт карт из приложения при переходе B → A |
| `PATCH /api/v1/me/payment-methods/:id` | Auth | Редактирование, включение/отключение, порядок |
| `DELETE /api/v1/me/payment-methods/:id` | Auth | Удаление карты |
| `GET /api/v1/me/audit` | Auth | Журнал изменений карт |

### 3.2. Tauri IPC команды (UI ↔ Rust Core)

- **Auth & Sync:** `auth_start_twitch()`, `auth_get_status()`, `auth_logout()`, `sync_profile_from_server()`, `verify_cards_fingerprint()`
- **Bank WebView:** `bank_open(bank_code)`, `bank_close(bank_code)`, `bank_toggle_visibility(bank_code, hidden)`, `bank_toggle_blur(bank_code, blurred)`, `bank_clear_session(bank_code)`, `bank_get_statuses()`
- **Donations & Queue:** `donations_list(filter)`, `donations_send_test(payload)`, `donations_replay(donation_id)`, `donations_moderate(donation_id, decision)`, `queue_pause(paused)`, `queue_skip_current()`, `tts_stop()`
- **Widgets & Goals:** `widgets_list()`, `widgets_save(widget)`, `variations_save(variation)`, `media_import(file_path)`, `goals_crud(...)`, `obs_get_urls()`
- **Integrations & Security:** `integrations_save(provider, config, secret)`, `integrations_test(provider)`, `network_audit_log()`, `diagnostics_capture_protection()`

### 3.3. Локальный OBS WebSocket протокол (`ws://127.0.0.1:<port>/ws/widgets`)

Пример события запуска алерта:
```json
{
  "type": "alert:play",
  "payload": {
    "alert_id": "01940f22-...",
    "variation_id": "var_default",
    "donor_name": "SuperViewer",
    "amount_minor": 50000,
    "amount_formatted": "500 ₽",
    "currency": "RUB",
    "bank_code": "tbank",
    "message": "Удачи на стриме!",
    "duration_ms": 6000,
    "layout": "below",
    "media_url": "http://127.0.0.1:48120/media/abc.gif?token=...",
    "sound_url": "http://127.0.0.1:48120/media/ding.mp3?token=...",
    "sound_volume": 0.75
  }
}
```

Другие типы событий:
- `alert:skip` — прервать текущий воспроизводимый алерт;
- `goal:update` — обновить прогресс-бар цели сбора;
- `stats:update` — обновить виджеты последнего/топового донатера и бегущую строку.
