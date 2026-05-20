# Milestones

Each milestone is a shippable slice — something you can demo and commit by the end of the session. Work through them in order; each builds on the last.

---

## M1 — Blob store
**Days 1–2 · Goal: `docker push` completes without error, blobs land on disk**

No Postgres yet. No manifests. Just the blob upload/download flow, which is the foundation everything else sits on.

### Tasks

- [x] `cargo new gam` — scaffold project
- [x] Add dependencies to `Cargo.toml`: `axum`, `tokio`, `sha2`, `uuid`, `tower-http`, `tracing`, `tracing-subscriber`, `serde`, `serde_json`
- [x] `src/config.rs` — read `STORAGE_PATH` and `PORT` from environment
- [x] `src/main.rs` — axum router, bind to port, structured JSON logging
- [x] `GET /v2/` — return `{}` with `200 OK` (Docker checks this first)
- [ ] `POST /v2/<name>/blobs/uploads/` — generate UUID, create temp file, return `Location` header
- [ ] `PATCH /v2/<name>/blobs/uploads/<uuid>` — append body chunks to temp file
- [ ] `PUT /v2/<name>/blobs/uploads/<uuid>` — verify SHA-256 digest against `digest` query param, move file to `/data/blobs/sha256/<digest>`
- [ ] `HEAD /v2/<name>/blobs/<digest>` — check if file exists, return `Content-Length`
- [ ] `GET /v2/<name>/blobs/<digest>` — stream file to response
- [ ] `.env.example` with `STORAGE_PATH=/data PORT=5000`
- [ ] Manual smoke test (see checkpoint below)

### Checkpoint

```bash
cargo run &
docker tag hello-world localhost:5000/test/hello:latest
docker push localhost:5000/test/hello:latest
# Should complete without error

ls /tmp/gam-data/blobs/sha256/
# Should show blob files
```

---

## M2 — Manifest push/pull
**Days 3–4 · Goal: full `docker push` and `docker pull` round-trip works**

Add Postgres. Implement the manifest endpoints. After this milestone, a pushed image can be pulled back and run.

### Tasks

- [ ] Add dependencies: `sqlx` (features: `postgres`, `runtime-tokio`, `migrate`, `uuid`, `time`), `dotenv`
- [ ] `migrations/0001_create_manifests.sql`
- [ ] `migrations/0002_create_tags.sql`
- [ ] `migrations/0003_create_upload_sessions.sql`
- [ ] Move upload session state from in-memory (M1 used a `HashMap`) to Postgres
- [ ] `src/storage/metadata.rs` — Postgres queries: insert manifest, upsert tag, get manifest by tag/digest, list tags
- [ ] `PUT /v2/<name>/manifests/<reference>` — store manifest content + media type, upsert tag row
- [ ] `GET /v2/<name>/manifests/<reference>` — resolve tag → digest if needed, return manifest with correct `Content-Type`
- [ ] `GET /v2/<name>/tags/list` — return `{"name": "<name>", "tags": [...]}`
- [ ] `GET /readyz` — verify Postgres connectivity, return `200` or `503`
- [ ] `GET /healthz` — always `200 OK`
- [ ] `docker-compose.yml` with `gam` + `postgres` services
- [ ] End-to-end test (see checkpoint below)

### Checkpoint

```bash
docker compose up -d
docker tag alpine localhost:5000/test/alpine:latest
docker push localhost:5000/test/alpine:latest

docker rmi localhost:5000/test/alpine:latest   # delete local copy
docker pull localhost:5000/test/alpine:latest  # pull back from registry
docker run --rm localhost:5000/test/alpine:latest echo "it works"
# → "it works"
```

---

## M3 — Docker image and multi-stage build
**Days 5–6 · Goal: production container image under 20MB**

Containerise the registry itself. After this milestone, the registry can run anywhere Docker runs — no Rust toolchain needed.

### Tasks

- [ ] `Dockerfile` — multi-stage build:
  - Stage 1 (`builder`): `rust:1.78-alpine`, install `musl-tools`, build with `RUSTFLAGS="-C target-feature=+crt-static"`
  - Stage 2 (`runtime`): `alpine:3.19`, copy binary, create non-root user `gam`, set `USER gam`
- [ ] Verify final image size: `docker image ls gam` — must be under 20MB
- [ ] Update `docker-compose.yml` to build from `Dockerfile` instead of `cargo run`
- [ ] `.dockerignore` — exclude `target/`, `.git/`, `*.md`
- [ ] `README.md` quickstart section — `docker compose up` instructions
- [ ] Verify `NF-12`: container runs as non-root (`docker inspect` → `User` field)

### Checkpoint

```bash
docker build -t gam:latest .
docker image ls gam
# SIZE column must be < 20MB

docker compose up -d
docker push localhost:5000/test/alpine:latest
# Push succeeds using the containerised registry
```

---

## M4 — Kubernetes deployment
**Days 7–8 · Goal: registry running on a local cluster, survives pod restart with data intact**

Write production-quality K8s manifests. After this milestone, the registry is deployable on any Kubernetes cluster with a single command.

### Tasks

- [ ] `k8s/pvc.yaml` — `PersistentVolumeClaim`, 5Gi, `ReadWriteOnce`
- [ ] `k8s/configmap.yaml` — `STORAGE_PATH`, `PORT`, `LOG_LEVEL`
- [ ] `k8s/secret.yaml.template` — placeholder for `DATABASE_URL` and `AUTH_PASSWORD_HASH` (committed without real values)
- [ ] `k8s/statefulset.yaml` — single replica, mounts PVC at `/data`, reads ConfigMap + Secret as env vars, liveness probe on `/healthz`, readiness probe on `/readyz`
- [ ] `k8s/service-clusterip.yaml` — port 5000, for in-cluster kubelet pulls
- [ ] `k8s/service-nodeport.yaml` — for external `docker push/pull` during development
- [ ] Deploy to minikube or k3s: `kubectl apply -f k8s/`
- [ ] Pod restart test (see checkpoint below)
- [ ] `docs/deployment.md` — full walkthrough: prerequisites, apply, configure docker daemon, push first image

### Checkpoint

```bash
kubectl apply -f k8s/
kubectl wait --for=condition=ready pod -l app=gam --timeout=60s

# Push an image
docker push localhost:<nodeport>/test/alpine:latest

# Delete the pod — simulates a crash or rolling restart
kubectl delete pod gam-0
kubectl wait --for=condition=ready pod -l app=gam --timeout=60s

# Pull the image — must still be there
docker pull localhost:<nodeport>/test/alpine:latest
# ✓ Image survives pod restart
```

---

## M5 — Auth and web UI
**Days 9–10 · Goal: password-protected registry with a browsable tag list**

Add HTTP Basic auth and a minimal web UI. After this milestone, the registry is ready to be pointed at by the job runner.

### Tasks

- [ ] `src/auth.rs` — Basic auth middleware: decode `Authorization` header, verify password against bcrypt hash stored in `SECRET_AUTH_PASSWORD_HASH` env var
- [ ] Apply auth middleware to all `/v2/*` routes (not `/healthz` or `/readyz`)
- [ ] Unauthenticated requests return `401` with `WWW-Authenticate: Basic realm="gam"`
- [ ] `docs/auth.md` — how to generate a bcrypt hash, configure the Secret, set up `imagePullSecrets`
- [ ] `src/api/ui.rs` — `GET /ui` returns an HTML page listing repositories and tags (query Postgres, render with string templating — no JS framework needed)
- [ ] UI shows per-tag: tag name, manifest digest (truncated), push timestamp
- [ ] Update `k8s/secret.yaml.template` with `AUTH_PASSWORD_HASH` field
- [ ] `docs/integration.md` — how to point the job runner at this registry: `imagePullSecrets`, in-cluster hostname, example pod spec

### Checkpoint

```bash
# Unauthenticated pull should fail
docker pull localhost:<nodeport>/test/alpine:latest
# Error: unauthorized

# Authenticated pull should succeed
docker login localhost:<nodeport>
docker pull localhost:<nodeport>/test/alpine:latest
# ✓ Pull succeeds

# Web UI
curl http://localhost:<nodeport>/ui
# ✓ Returns HTML listing pushed repositories and tags
```

---

## Post-v1 ideas

These are out of scope for the initial build but worth noting for future work:

- **Garbage collection** — delete untagged blobs, reclaim disk space
- **TLS** — terminate HTTPS inside the binary using `rustls`, remove the need for `insecure-registries` in Docker daemon config
- **Storage backends** — abstract the blob store behind a trait, add an S3/MinIO backend
- **Webhook notifications** — fire an HTTP callback when an image is pushed (useful for triggering CI)
- **Multi-arch manifests** — OCI image index support for `linux/amd64` + `linux/arm64`
