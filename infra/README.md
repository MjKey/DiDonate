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

## Резервное копирование и ротация сессий на VPS
- `scripts/backup-postgres.sh` — ежедневный дамп PostgreSQL (`pg_dump -Fc`, права `600`, хранение 14 дней).
- `scripts/rotate-sessions.sh` — очистка истёкших записей в `sessions`, `oauth_states`, `desktop_auth_codes`.

Пример cron на сервере (`crontab -e`):
```cron
0 3 * * * /opt/didonate/infra/scripts/backup-postgres.sh >> /var/log/didonate-backup.log 2>&1
15 * * * * /opt/didonate/infra/scripts/rotate-sessions.sh >> /var/log/didonate-rotate.log 2>&1
```
