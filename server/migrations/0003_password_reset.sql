CREATE TABLE password_reset_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    CHECK (expires_at > created_at)
);

CREATE INDEX password_reset_tokens_user_active_idx
    ON password_reset_tokens(user_id, expires_at)
    WHERE used_at IS NULL;

CREATE TABLE password_reset_limits (
    identifier_hash BYTEA PRIMARY KEY,
    window_started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    attempts BIGINT NOT NULL DEFAULT 0 CHECK (attempts >= 0)
);
