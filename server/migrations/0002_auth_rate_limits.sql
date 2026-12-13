CREATE TABLE auth_rate_limits (
    identifier_hash BYTEA PRIMARY KEY,
    window_started_at TIMESTAMPTZ NOT NULL,
    attempts BIGINT NOT NULL DEFAULT 0 CHECK (attempts >= 0)
);

CREATE INDEX auth_rate_limits_window_idx
    ON auth_rate_limits(window_started_at);
