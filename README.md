# GAM

Push and pull images with standard Docker tooling - no custom client, no third-party dependency,
no rate limits. Deploy it alongside your workloads on Kubernetes and own your image storage completely.

```
docker push gam.local:5000/myimage:latest
docker pull gam.local:5000/myimage:latest
```

Built with Rust, backed by PostgreSQL, deployed as a Kubernetes StatefulSet.

---

## Why gam?
*A gam is a meeting of whales at sea - or a fleet of ships gathering in harbour.*

Most teams reach for Docker Hub or GHCR without thinking about it. That works
until you hit rate limits, need air-gapped deployments, or want your job runner
workers to pull images from inside the cluster without touching the public internet.
`gam` is the alternative you run yourself.

---

## Status

| Milestone | Status |
|-----------|--------|
| M1 - blob store | planned |
| M2 - Manifest push/pull | planned |
| M3 - Docker image + multi-stage build | planned |
| M4 - Kubernetes deployment | planned |
| M5 - Auth + web UI | planned |

---

## Quickstart (local)

**Prerequisites**: Docker, Rust toolchain, a running Postgres instance.

```bash
# Clone and configure
git clone https://github.com/milo46/gam
cd gam
cp .env.example .env

# Run migrations
cargo install sqlx-cli
sqlx migrate run

# Start the registry
cargo run

# Push a test image
docker tag hello-world localhost:5000/hello:latest
docker push localhost:5000/hello:latest
```

Or with Docker Compose (Postgres included):

```bash
docker compose up
```

---

## Quickstart (Kubernetes)

### Configuration
Before deploying to your cluster, you need to create a file `k8s/secret.yaml` based on the `secret.yaml.template` file and fill in your secrets (database and registry api key).
```yaml
DATABASE_USER: "<db_user>"
DATABASE_PASSWORD: "<db_password>"
DATABASE_NAME: "gam"
SECRET_AUTH_PASSWORD_HASH: "<bcrypt_hash>"
```

### Deployment
```bash
kubectl apply -f k8s/
```

### Reaching the registry (Option #1)
```bash
# Run this in a separate terminal.
kubectl -n gam port-forward svc/gam 5000:5000

# Remember to login if it's your first run.
docker login localhost:5000

docker push localhost:5000/myimage:latest
```

See [docs/deployment.md](docs/deployment.md) for a full walkthrough.

---

## Documentation

| Document | Contents |
|----------|----------|
| [docs/architecture.md](docs/architecture.md) | Component map, data model, design decisions |
| [docs/requirements.md](docs/requirements.md) | Functional and non-functional requirements |
| [docs/milestones.md](docs/milestones.md) | Delivery plan, per-milestone task lists and checkpoints |
| [docs/deployment.md](docs/deployment.md) | Kubernetes setup, configuration reference |
| [docs/auth.md](docs/auth.md) | Credential setup, imagePullSecrets |
| [docs/oci-spec.md](docs/oci-spec.md) | Which spec endpoints are implemented and how |

---

## Tech stack

- **Rust** - `axum`, `tokio`, `sqlx`, `sha2`, `tower-http`, `tracing`
- **PostgreSQL** - manifest metadata, tag index, upload sessions
- **Kubernetes** - StatefulSet, PersistentVolumeClaim, ConfigMap, Secret
- **Docker** - multi-stage build, target image < 20MB

---

## License

MIT
