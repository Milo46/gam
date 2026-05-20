# Requirements

## Functional Requirements

### Core protocol (OCI Distribution Spec v1.1)

| ID | Requirement |
|----|-------------|
| F-01 | The registry MUST respond to `GET /v2/` with `200 OK` to signal OCI compatibility |
| F-02 | The registry MUST support monolithic blob upload via `POST` + `PUT` |
| F-03 | The registry MUST support chunked blob upload via `POST` + one or more `PATCH` + `PUT` |
| F-04 | The registry MUST verify the SHA-256 digest of every blob on upload completion |
| F-05 | The registry MUST serve blobs by digest via `GET /v2/<name>/blobs/<digest>` |
| F-06 | The registry MUST support existence checks via `HEAD /v2/<name>/blobs/<digest>` |
| F-07 | The registry MUST accept image manifests via `PUT /v2/<name>/manifests/<reference>` |
| F-08 | The registry MUST serve manifests by tag or digest via `GET /v2/<name>/manifests/<reference>` |
| F-09 | The registry MUST return a list of tags via `GET /v2/<name>/tags/list` |
| F-10 | Manifest `Content-Type` MUST be preserved and returned verbatim on GET |

### Authentication

| ID | Requirement |
|----|-------------|
| F-11 | ALL API endpoints MUST require HTTP Basic authentication |
| F-12 | Credentials MUST be stored as a bcrypt hash in a Kubernetes Secret |
| F-13 | Unauthenticated requests MUST receive `401 Unauthorized` with a `WWW-Authenticate` header |

### Storage

| ID | Requirement |
|----|-------------|
| F-14 | Blobs MUST be stored as flat files in a content-addressable layout: `<storage_root>/blobs/sha256/<digest>` |
| F-15 | In-progress uploads MUST be written to a temporary path and moved atomically on completion |
| F-16 | Manifest content, media type, and digest MUST be persisted in PostgreSQL |
| F-17 | Tags MUST be stored as mutable pointers to a manifest digesst in PostgreSQL |
| F-18 | Upload sessions MUST be tracked in PostgreSQL with a UUID, repository, and byte offset |

### Web UI

| ID | Requirement |
|----|-------------|
| F-19 | A web UI MUST be served at `GET /ui` listing repositories |
| F-20 | Each repository view MUST list tags, their manifest digest, and push timestamp |

---

## Non-functional requirements

### Performance

| ID | Requirement |
|----|-------------|
| NF-01 | Blob uploads and downloads MUST stream the request/response body - no full buffering in memory |
| NF-02 | The registry MUST handle concurrent uploads without data corruption (upload sessions are isolated by UUID) |

### Observability

| ID | Requirement |
|----|-------------|
| NF-03 | All requests MUST be logged in structured JSON format (compatible with K8s log aggregation) |
| NF-04 | Log entries MUST include: method, path, status code, latency, and repository name where applicable |
| NF-05 | The registry MUST expose a `GET /healthz` endpoint returning `200 OK` for Kubernetes liveness probes |
| NF-06 | The registry MUST expose a `GET /readyz` endpoint that checks Postgres connectivity before returning `200 OK` |

### Reliability

| ID | Requirement |
|----|-------------|
| NF-07 | Blob storage MUST survive pod restarts via a PersistentVolumeClaim |
| NF-08 | Postgres data MUST survive pod restarts via the same PersistentVolumeClaim or an external DB |
| NF-09 | A partially uploaded MUST NOT be visible to pull requests until the upload is completed and digest-verified |


### Security

| ID | Requirement |
|----|-------------|
| NF-10 | Credentials MUST NOT appear in logs or error responses |
| NF-11 | The Kubernetes Secret containing credentials MUST be mounted as an environment variable, not a ConfigMap |
| NF-12 | The container MUST run as a non-root user |

### Build and deployment

| ID | Requirement |
|----|-------------|
| NF-13 | The production Docker image MUST use a multi-stage build |
| NF-14 | The final image MUST be under 20MB |
| NF-15 | The binary MUST be statically linked for portability across Linux distribution |
| NF-16 | Database migrations MUST be embedded in the binary and run on startup via `sqlx::migrate!` |
| NF-17 | All Kubernetes manifests MUST be declarative YAML in `k8s/` and applicable with a single `kubectl apply -f k8s/` |

---

## Out of scope (v1)

The following are explicitly deferred to avoid scope creep:

- Image deletion and garbage collection
- Multi-node replication or high availability
- TLS termination inside the binary (handle at ingress level)
- OCI referrers API (`GET /v2/<name>/referrers/<digest>`)
- Webhook notification on push
- Storage backends other than local filesystem (no S3 in v1)
