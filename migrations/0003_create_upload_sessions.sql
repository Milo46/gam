CREATE TABLE upload_sessions (
    pk BIGSERIAL PRIMARY KEY,
    uuid UUID NOT NULL UNIQUE,
    repository TEXT NOT NULL,
    offset_bytes BIGINT NOT NULL DEFAULT 0 CHECK (offset_bytes >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL DEFAULT (now() + interval '24 hours')
);

CREATE INDEX idx_upload_sessions_expires_at ON upload_sessions(expires_at);
CREATE INDEX idx_upload_sessions_repository ON upload_sessions(repository);
