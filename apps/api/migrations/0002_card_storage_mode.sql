-- Existing accounts retain their current behaviour; new accounts must choose a mode.
ALTER TABLE users ADD COLUMN card_storage_mode TEXT
    CHECK (card_storage_mode IN ('server', 'app_only'));

UPDATE users SET card_storage_mode = 'server';
