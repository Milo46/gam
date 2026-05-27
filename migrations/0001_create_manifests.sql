CREATE TABLE manifests (
    id BIGSERIAL PRIMARY KEY,
    repository TEXT NOT NULL,
    manifest_digest TEXT NOT NULL UNIQUE,
    media_type TEXT,
    schema_version INT,
    config_digest TEXT,
    config_size BIGINT,
    created_at TIMESTAMPTZ DEFAULT now(),
    total_size BIGINT,
    raw_manifest JSONB NOT NULL
);

CREATE TABLE manifest_blobs (
    manifest_id BIGINT NOT NULL REFERENCES manifests(id) ON DELETE CASCADE,
    ord INT NOT NULL,
    blob_digest TEXT NOT NULL,
    blob_size BIGINT,
    media_type TEXT,
    PRIMARY KEY (manifest_id, ord)
);

CREATE INDEX manifests_by_repo ON manifests(repository);
CREATE INDEX manifest_blobs_digest_idx ON manifest_blobs(blob_digest);
