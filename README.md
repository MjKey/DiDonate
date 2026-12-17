<div align="center">

<img src="apps/web/public/logo.png" width="112" height="112" alt="DiDonate Logo" />

# DiDonate

**Прямые донаты стримерам на банковскую карту без комиссий посредников**  
Приватный QR-код • Локальный клиент для Windows • Виджеты OBS и озвучка TTS • DonationAlerts

[![CI — Test, Build & Artifacts](https://img.shields.io/github/actions/workflow/status/MjKey/DiDonate/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=CI%20%26%20Build)](https://github.com/MjKey/DiDonate/actions/workflows/ci.yml)
[![Deploy to di.mjkey.ru](https://img.shields.io/github/actions/workflow/status/MjKey/DiDonate/deploy.yml?branch=main&style=for-the-badge&logo=docker&logoColor=white&label=Deploy)](https://github.com/MjKey/DiDonate/actions/workflows/deploy.yml)
[![Live Site](https://img.shields.io/badge/%D0%A1%D0%B0%D0%B9%D1%82-di.mjkey.ru-F43F8E?style=for-the-badge&logo=twitch&logoColor=white)](https://di.mjkey.ru)
[![Download Windows App](https://img.shields.io/badge/%D0%A1%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C-Windows_Client-FF9A76?style=for-the-badge&logo=windows&logoColor=110D1C)](https://github.com/MjKey/DiDonate/actions/workflows/ci.yml)

![Rust](https://img.shields.io/badge/Rust-1.8x-DEA584?style=flat-square&logo=rust&logoColor=black)
![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?style=flat-square&logo=tauri&logoColor=black)
![Next.js](https://img.shields.io/badge/Next.js-15-000000?style=flat-square&logo=nextdotjs&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-5.7-3178C6?style=flat-square&logo=typescript&logoColor=white)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-16-4169E1?style=flat-square&logo=postgresql&logoColor=white)
![Tailwind CSS](https://img.shields.io/badge/Tailwind-3.4-06B6D4?style=flat-square&logo=tailwindcss&logoColor=white)
[![License: MIT](https://img.shields.io/badge/License-MIT-8B5CF6?style=flat-square)](LICENSE)
[![Last Commit](https://img.shields.io/github/last-commit/MjKey/DiDonate?style=flat-square&color=F43F8E)](https://github.com/MjKey/DiDonate/commits/main)

[Сайт](https://di.mjkey.ru) • [F.A.Q.](https://di.mjkey.ru/faq) • [Возможности](#-возможности) • [Как это работает](#-как-это-работает) • [Быстрый старт](#-быстрый-старт-для-стримеров) • [Флаг `-dev`](#-параметры-запуска-и-режим--dev) • [Свой сервер](#-размещение-на-своём-сервере-self-hosting) • [Документация](#-карта-документации)

</div>

---

**DiDonate** позволяет зрителям отправлять переводы напрямую по номеру карты стримера без комиссий платёжных шлюзов, а десктопное приложение на Windows автоматически ловит входящие поступления, запускает красивые алерты в **OBS**, читает сообщения голосом (**TTS**) и при желании дублирует уведомления в **DonationAlerts**, **Discord / Webhook** и чат **Twitch**.

---

## ✨ Возможности

| Направление | Что умеет DiDonate |
| :--- | :--- |
| **0% комиссии платформы** | Деньги идут напрямую от зрителя на карту стримера — сервис не удерживает процент и не хранит средства. |
| **Персональная донат-страница** | Быстрый вход через Twitch, выбор банков (Т-Банк, Сбербанк, Альфа-Банк и др.), настройка темы, текста и короткой ссылки `/u/<slug>`. |
| **Приватный QR и Mobile Mode** | Донатер сканирует QR телефоном и в два нажатия копирует номер карты и комментарий — ник и сообщение остаются в браузере и не сохраняются на сервере. |
| **Два режима хранения карт** | **«На сервере»** (страница работает 24/7) или **«Только через приложение»** (реквизиты хранятся локально на ПК и передаются странице только при запущенном клиенте). |
| **Безопасный мониторинг банков** | Встроенные изолированные окна (WebView2) в режиме только чтения, фильтр официальных доменов банка, скрытие окон от захвата экрана в OBS/Discord и размытие баланса. |
| **OBS-виджеты и TTS** | Локальный сервер для Browser Source: конструктор вариаций AlertBox с медиафайлами и анимациями, полосы целей (Donation Goal), статистика, бегущая строка, `.txt` StreamLabels и озвучка (Windows TTS / локальный ONNX / BYOK). |
| **Модерация и горячие клавиши** | Стоп-слова, чёрный список ников, премодерация и глобальные хоткеи Windows (`Ctrl+Alt+S` пропуск, `Ctrl+Alt+T` стоп TTS, `Ctrl+Alt+P` пауза). |
| **Интеграции и свой API** | Асинхронная отправка в DonationAlerts (`custom_alert`), HMAC-вебхуки (Discord, Streamer.bot, SAMMI, n8n), анонсы в чат Twitch + локальные REST и WebSocket API. |

---

## 🧭 Как это работает

```mermaid
flowchart LR
  Donor["Зритель (ПК или телефон)"] --> Web["Страница /u/slug + QR"]
  Web --> BankApp["Перевод в приложении банка (0% комиссии)"]
  BankApp --> Desktop["DiDonate Desktop (Windows)"]
  Desktop --> OBS["OBS Browser Source + TTS + Цели"]
  Desktop --> Ext["DonationAlerts / Webhook / Twitch Chat"]
```

1. **Настройка страницы:** стример заходит на [di.mjkey.ru](https://di.mjkey.ru) через Twitch, выбирает режим хранения карт и указывает реквизиты.
2. **Оплата зрителем:** на странице `/u/<slug>` донатер вводит ник и текст, копирует карту и готовый комментарий (или сканирует QR с телефона).
3. **Алерты на стриме:** локальное приложение открывает нужный онлайн-банк в защищённом окне, фиксирует новые входящие переводы и мгновенно показывает алерт в OBS.

> Подробно о том, какие данные хранит сервер, а какие остаются исключительно на вашем компьютере, читайте в разделе [F.A.Q.](https://di.mjkey.ru/faq).

---

## 🚀 Быстрый старт для стримеров

1. **Откройте сайт:** перейдите на [di.mjkey.ru](https://di.mjkey.ru) и нажмите **«Создать страницу через Twitch»**.
2. **Выберите режим карт:** «На сервере» (работает всегда) или «Только через приложение» (работает, пока запущен клиент на ПК).
3. **Скачайте приложение для Windows:** перейдите в последний успешный запуск [CI & Build](https://github.com/MjKey/DiDonate/actions/workflows/ci.yml) и скачайте артефакт `didonate-desktop-windows-*` (`.exe` установщик NSIS или `.msi`).
4. **Подключите банк и OBS:** авторизуйтесь в приложении через Twitch, откройте нужный банк во вкладке **«Мониторинг банков»** и вставьте ссылку **AlertBox** из вкладки **«OBS и Алерты»** в OBS Studio (Browser Source).

---

## 🎬 Параметры запуска и режим `-dev`

Для записи обзорных видео, туториалов и локальной демонстрации в десктопном приложении предусмотрен флаг запуска `-dev`:

```powershell
# Запуск из командной строки Windows
.\didonate-desktop.exe -dev
```

Поддерживаются также `--dev` или переменная окружения `DIDONATE_DEV=1`.

**Что делает режим `-dev`:**
- отключает защиту окон банков от захвата экрана (`SetWindowDisplayAffinity`), чтобы окна нормально записывались в OBS, ShareX и видеозахвате;
- отключает авторазмытие баланса и операций по умолчанию при открытии окон банков (ручная кнопка размытия по-прежнему доступна);
- снимает ограничения на список доменов и разрешает `http://` / любые тестовые страницы в «Другом банке»;
- упрощает проверку тестовых номеров карт в приложении (принимаются любые 12–19 цифр);
- разрешает открывать локальные OBS-виджеты и `/api/v1/*` в обычном браузере во время записи без токена в URL;
- добавляет индикатор `DEV · запись` в интерфейсе и заголовках окон.

### Работа со своим сервером

Чтобы направить десктопный клиент на собственный домен вместо `di.mjkey.ru`, задайте переменную окружения:

```powershell
$env:DIDONATE_API_URL = "https://donate.example.com"
.\didonate-desktop.exe
```

---

## 🏠 Размещение на своём сервере (Self-Hosting)

Весь стек DiDonate готов к запуску на собственном VPS или домашнем сервере через Docker Compose:

1. Скопируйте [infra/.env.example](infra/.env.example) в `.env` и заполните параметры PostgreSQL и Twitch OAuth.
2. Настройте домен и проксирование (пример конфига — [infra/nginx/di.mjkey.ru.conf](infra/nginx/di.mjkey.ru.conf), внутренние порты: Web `127.0.0.1:3110`, API `127.0.0.1:3111`).
3. Запустите сервисы по инструкции [infra/README.md](infra/README.md) с использованием [infra/docker-compose.prod.yml](infra/docker-compose.prod.yml).
4. Для регулярного обслуживания доступны готовые скрипты резервного копирования [infra/scripts/backup-postgres.sh](infra/scripts/backup-postgres.sh) и ротации сессий [infra/scripts/rotate-sessions.sh](infra/scripts/rotate-sessions.sh).

---

## 🧱 Технологический стек и структура

| Модуль | Стек | Назначение |
| :--- | :--- | :--- |
| [`apps/web`](apps/web) | Next.js 15 (App Router), TypeScript, Tailwind CSS | Сайт `di.mjkey.ru`, `/faq`, личный кабинет, страница доната `/u/[slug]`, QR |
| [`apps/api`](apps/api) | Rust, Axum, SQLx, PostgreSQL | Twitch OAuth 2.0, REST API, relay-подключение для десктопного режима |
| [`apps/desktop`](apps/desktop) | Rust, Tauri v2, WebView2, Axum, SQLCipher, React | Клиент Windows, изолированные окна банков, локальный OBS-сервер, TTS, трей |
| [`crates/donate-core`](crates/donate-core) | Rust | Реестр банков, валидация реквизитов, сборка и парсинг комментариев |
| [`crates/bank-adapters`](crates/bank-adapters) | Rust + JS | Read-only наблюдатели банков (Т-Банк, Сбербанк, Альфа-Банк, Generic) и тесты |
| [`crates/integrations`](crates/integrations) | Rust | Очередь доставки: DonationAlerts, HMAC Webhooks, Twitch Chat |
| [`infra`](infra) | Docker Compose, Nginx, GitHub Actions | Продакшен-деплой, бэкапы и CI/CD-артефакты |

> Все сборки, линтинг и тесты выполняются на **GitHub Actions** ([.github/workflows/ci.yml](.github/workflows/ci.yml)).

---

## 📚 Карта документации

- [🌐 Частые вопросы и безопасность на сайте (F.A.Q.)](https://di.mjkey.ru/faq)
- [📘 Руководство пользователя (настройка банков, OBS и советы)](docs/USER-GUIDE.md)
- [🏛️ Архитектура системы (`docs/01-ARCHITECTURE.md`)](docs/01-ARCHITECTURE.md)
- [🔒 Приватность и модель безопасности (`docs/02-SECURITY-PRIVACY.md`)](docs/02-SECURITY-PRIVACY.md)
- [💳 Веб-страница и QR (`docs/03-WEB-AND-QR-SPEC.md`)](docs/03-WEB-AND-QR-SPEC.md)
- [🏦 Десктопный клиент и банковские адаптеры (`docs/04-DESKTOP-AND-BANKS.md`)](docs/04-DESKTOP-AND-BANKS.md)
- [🎛️ Виджеты OBS, TTS и интеграции (`docs/05-WIDGETS-AND-INTEGRATIONS.md`)](docs/05-WIDGETS-AND-INTEGRATIONS.md)
- [🗄️ Схемы БД и API (`docs/06-DATABASE-AND-API.md`)](docs/06-DATABASE-AND-API.md)
- [⚙️ Режимы хранения карт (`docs/07-CARD-STORAGE-MODES.md`)](docs/07-CARD-STORAGE-MODES.md)
- [✅ Чек-лист аудита безопасности (`docs/08-SECURITY-AUDIT-CHECKLIST.md`)](docs/08-SECURITY-AUDIT-CHECKLIST.md)
- [🗺️ Структура проекта](STRUCTURE.md) • [🛣️ Roadmap](ROADMAP.md) • [📝 Журнал работ](notes.md) • [📜 Лицензия MIT](LICENSE)
