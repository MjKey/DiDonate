# 01 — Архитектура системы DiDonate

## 1. Обзор и границы доверия (Trust Boundaries)

Система строится по принципу жёсткого разделения на **три изолированные зоны доверия**, чтобы минимизировать поверхность атаки и гарантировать конфиденциальность финансовых данных стримера и личных сообщений зрителей:

1. **Public / Cloud Zone (`apps/web`, `apps/api`, PostgreSQL):**
   - Отвечает только за авторизацию через Twitch OAuth 2.0, хранение публичной витрины стримера (название, тема, выбранные банки, номера карт для перевода, опциональное имя получателя).
   - **Никогда не обрабатывает** банковские учётные данные, историю операций, суммы и тексты донатов.
2. **Streamer Local Trusted Zone (`apps/desktop`, локальный `axum`, `SQLCipher`, Windows Credential Manager):**
   - Выполняется исключительно на ПК стримера.
   - Хранит зашифрованную историю донатов, настройки OBS-виджетов, локальные медиафайлы, секреты интеграций (DonationAlerts OAuth, Webhook HMAC) и раздаёт виджеты в OBS Studio по `127.0.0.1`.
3. **Isolated Bank WebView Zone (`WebView2` с отдельным `data_directory` на каждый банк):**
   - Открывает официальные сайты онлайн-банков напрямую с ПК стримера.
   - Изолирована от основного окна приложения и других банков.
   - Имеет строго односторонний read-only IPC-мост (`RawBankTransaction` → Rust), не передающий пароли, cookies, балансы и HTML-дампы.

```mermaid
flowchart LR
    subgraph Cloud["Public / Cloud Zone (VPS)"]
        WEB["Web Frontend\n(Next.js)"]
        API["Backend API\n(Rust axum)"]
        PG[("PostgreSQL\n(профили и карты)")]
        WEB <--> API
        API <--> PG
    end

    subgraph Donor["Устройства донатера"]
        PC["Браузер на ПК\n(/u/slug + QR)"]
        MOB["Телефон\n(Mobile Copy Mode\nиз #hash QR)"]
        BANKAPP["Мобильный банк\n(прямой перевод)"]
        PC -->|URL + #hash\nне идёт на сервер| MOB
        MOB -->|Копия карты +\nкомментария| BANKAPP
    end

    PC <--> WEB
    MOB -->|Только GET /u/slug| WEB

    subgraph Local["Streamer Local Trusted Zone (Windows ПК)"]
        DESK["Desktop App\n(Rust + Tauri v2)"]
        LDB[("SQLCipher DB\n+ Win Credential Mgr")]
        OBS_SRV["Local Server\n127.0.0.1:port\n(HTTP + WebSocket)"]
        OBS["OBS Studio\n(Browser Source)"]
        DA["DonationAlerts API /\nWebhooks / Twitch"]

        subgraph WV["Isolated Bank WebView Zone"]
            B1["WebView2: Банк 1\n(отдельный профиль)"]
            B2["WebView2: Банк 2\n(отдельный профиль)"]
        end

        DESK <--> LDB
        B1 -->|Read-only\nRawBankTransaction| DESK
        B2 -->|Read-only\nRawBankTransaction| DESK
        DESK --> OBS_SRV
        OBS_SRV <--> OBS
        DESK -->|Async Forwarder| DA
    end

    API <-->|Twitch OAuth +\nпубличный конфиг карт| DESK
    BANKAPP -.->|Прямой перевод P2P| B1
```

---

## 2. Обоснование выбора технологического стека

### 2.1. Десктопное приложение на Rust: `Tauri v2` vs `wry + egui` vs `Electron`

| Критерий | **Tauri v2 (Выбран)** | `wry` + `egui` / `iced` | `Electron` |
| :--- | :--- | :--- | :--- |
| Встроенный браузер для банков | Системный `WebView2` (Chromium Edge) | Всё равно нужен `wry` (`WebView2`) | Встроенный Chromium |
| Совпадение рендера превью OBS-виджетов | **100%** (движок WebView2 = веб-стек OBS CEF) | Нет CSS/HTML рендера в UI, превью сложное | Да, но тяжёлое |
| Потребление памяти и размер бинарника | **~10–15 МБ** бинарник, малый RAM | ~8–12 МБ, но бедный UI для конструктора | 150+ МБ, высокий RAM |
| Изоляция профилей банков | Нативная поддержка отдельных `data_directory` | Нативная, но ручная обвязка IPC | Возможно через `partition` |
| Безопасность ядра | Вся криптография, БД, сеть и IPC на **Rust** | Rust | Node.js (сложнее изоляция) |

**Вывод:** **Tauri v2** даёт оптимальный баланс: вся критическая логика (парсер, дедупликация, `SQLCipher`, Windows Credential Manager, WinAPI защита от захвата, локальный `axum` сервер, очередь алертов, интеграции) написана на **Rust**, при этом у приложения есть нативный системный Chromium `WebView2` для современных банковских SPA и полноценный WYSIWYG-конструктор виджетов.

### 2.2. Серверный бэкенд: Rust (`axum` + `sqlx` + PostgreSQL)
- **Переиспользование кода:** `crates/donate-core` используется одновременно на сервере и в десктопном клиенте — валидация карт, лимиты банков, форматы комментариев гарантированно идентичны.
- **Производительность и стоимость хостинга:** один бинарник с минимальным потреблением RAM на VPS.
- **Безопасность памяти и строгая типизация:** минимизация уязвимостей при работе с OAuth и пользовательскими данными.

### 2.3. Веб-фронтенд: Next.js (App Router + TypeScript + Tailwind CSS)
- **SSR для публичных страниц `/u/<slug>`:** мгновенный рендер на слабых мобильных устройствах при сканировании QR и генерация корректных OpenGraph/Twitter-метатегорий для красивых превью ссылок в Twitch-чате, Discord и Telegram.
- **Быстрый старт и строгая клиентская работа с `#hash`:** весь разбор фрагмента QR-кода выполняется на клиенте в браузере.

---

## 3. Полный жизненный цикл одного доната

```mermaid
sequenceDiagram
    actor Donor as Донатер (ПК / Телефон)
    participant Web as Сайт (apps/web)
    participant Bank as Онлайн-банк стримера
    participant WV as Изолированный WebView2
    participant Core as Rust Core (Tauri)
    participant OBS as OBS Browser Source
    participant DA as DonationAlerts / Webhook

    Donor->>Web: Открывает /u/streamer_slug
    Web-->>Donor: Показывает банки, карту и форму
    Donor->>Web: Выбирает банк, вводит ник и сообщение
    Web-->>Donor: Собирает комментарий + генерирует QR (#hash)
    Donor->>Web: Сканирует QR телефоном (Mobile Copy Mode)
    Donor->>Bank: Переводит по номеру карты с готовым комментарием

    Note over WV,Core: Банк открыт локально у стримера (Stream-Safe)
    Bank-->>WV: В ленте операций появляется новый входящий перевод
    WV->>Core: IPC: RawBankTransaction (tx_id, amount, raw_comment, ts)
    Core->>Core: Проверка dedup_key (SHA-256) и BaselineSync
    Core->>Core: CommentParser -> (donor_name, message)
    Core->>Core: Сохранение в SQLCipher + проверка модерации
    par Локальный вывод и внешние мосты
        Core->>OBS: WebSocket event alert:play + TTS
        Core->>DA: Async Forwarder (POST custom_alert + retries)
    end
```

---

## 4. Автономность и отказоустойчивость

- **Падение или недоступность сайта не ломают стрим:** десктопное приложение кэширует профиль стримера и карты локально. Мониторинг банков, OBS-виджеты, TTS и история работают 100% автономно.
- **Падение интернета или DonationAlerts API не блокируют OBS:** отправка во внешние сервисы вынесена в асинхронную персистентную очередь (`forward_deliveries`) с повторными попытками.
- **Перезапуск приложения во время стрима:** `seen_transactions` в локальной БД гарантирует, что уже проигранные донаты не сработают повторно, а новые за время перезапуска (в пределах окна догрузки) будут подхвачены при первом обновлении ленты банка.
