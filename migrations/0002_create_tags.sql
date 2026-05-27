CREATE TABLE tags (
    id BIGSERIAL PRIMARY KEY,
    repository TEXT NOT NULL,
    name TEXT NOT NULL,
    manifest_digest TEXT NOT NULL,
    manifest_id BIGINT FOREIGN KEY manifests(pk),
    created_at TIMESTAMPTZ DEFAULT now(),
    updated_at TIMESTAMPTZ DEFAULT now()
);

ALTER TABLE tags
    ADD CONSTRAINT tags_repo_name_unique UNIQUE (repository, name);

ALTER TABLE tags
    ADD CONSTRAINT tags_manifest_fk FOREIGN KEY (manifest_id)
        REFERENCES manifests(pk) ON DELETE RESTRICT;

CREATE INDEX idx_tags_manifest_digest ON tags(manifest_digest);
CREATE INDEX idx_tags_by_repo ON tags(repository);
