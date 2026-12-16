-- One-time codes that the desktop app exchanges for a desktop session token.
CREATE TABLE IF NOT EXISTS desktop_auth_codes (
    code_hash BYTEA PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_desktop_auth_codes_expires_at
    ON desktop_auth_codes (expires_at);
