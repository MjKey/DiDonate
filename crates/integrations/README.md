# crates/integrations - Мосты и внешние интеграции

Асинхронная подсистема доставки уведомлений о распознанных донатах во внешние стриминговые сервисы и автоматизации.

## Зона ответственности
- Унифицированный трейт `DonationForwarder` и очередь доставки с экспоненциальным backoff и сохранением статуса в локальной БД (ошибки сети никогда не блокируют локальный OBS-алерт).
- **DonationAlerts API:** OAuth2 (`oauth-custom_alert-store`) и отправка кастомных оповещений через `POST /api/v1/custom_alert`.
- **Outgoing Webhooks:** отправка JSON-событий с подписью `X-DiDonate-Signature` (HMAC-SHA256) для Streamer.bot, SAMMI, Discord, Telegram и n8n.
- **Twitch Chat Bot (опционально):** отправка сообщения с благодарностью в чат канала.
- Архитектурный задел под DonatePay, StreamElements, Streamlabs и OBS WebSocket.
