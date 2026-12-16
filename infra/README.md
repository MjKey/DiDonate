# infra — Инфраструктура и деплой на `di.mjkey.ru`

Конфигурация для развёртывания веб-платформы (`apps/web`) и серверного API (`apps/api`) на сервере **`ssh mysite`** (`212.193.18.168`) по адресу **`https://di.mjkey.ru`**.

## Схема развёртывания на VPS (`ssh mysite`)
- Рабочий каталог на сервере: `/opt/didonate`
- Порты за `nginx` (только `127.0.0.1`):
  - `127.0.0.1:3110` → Next.js (`apps/web`)
  - `127.0.0.1:3111` → Rust API (`apps/api`)
- Конфигурация `nginx`: `/etc/nginx/sites-available/di.mjkey.ru` (SSL от Let's Encrypt через `certbot --nginx`).

## Содержимое каталога
- `placeholder/index.html` — стартовая страница статуса для `https://di.mjkey.ru` до запуска контейнеров Фазы 1.
- `nginx/di.mjkey.ru.conf` — эталонный конфиг `nginx` с security headers и шаблоном проксирования на `3110`/`3111`.
- `docker-compose.prod.yml` — продакшен-стек (`postgres:16-alpine`, `ghcr.io/mjkey/didonate-api`, `ghcr.io/mjkey/didonate-web`).
- `.env.example` — шаблон переменных окружения для `/opt/didonate/.env`.

## Необходимые GitHub Secrets для автодеплоя (`.github/workflows/deploy.yml`)
Чтобы GitHub Actions автоматически обновлял `https://di.mjkey.ru` после пуша в `main`, в настройках репозитория **Settings → Secrets and variables → Actions** добавляются:
- `DEPLOY_HOST` (`212.193.18.168`)
- `DEPLOY_USER` (`root`)
- `DEPLOY_SSH_KEY` (приватный ключ для входа на сервер)
