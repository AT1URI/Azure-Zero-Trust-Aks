<div align="center">

# Azure Zero-Trust AKS

**Rust Control-Plane API • Azure Workload Identity & Key Vault CSI • Private AKS / ACR • Kyverno + Keyless Cosign GitOps**

[![CI - Rust Test, Helm Lint, Trivy & Sign](https://github.com/AT1URI/azure-zero-trust-aks/actions/workflows/ci.yaml/badge.svg?branch=main)](https://github.com/AT1URI/azure-zero-trust-aks/actions/workflows/ci.yaml)
[![GitOps - Promote Digest Tag to Dev Values](https://github.com/AT1URI/azure-zero-trust-aks/actions/workflows/gitops-promote.yaml/badge.svg?branch=main)](https://github.com/AT1URI/azure-zero-trust-aks/actions/workflows/gitops-promote.yaml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

![Rust](https://img.shields.io/badge/Rust-Axum_%2B_Tokio-000000?logo=rust&logoColor=white)
![Azure AKS](https://img.shields.io/badge/Azure-Private_AKS_1.31-0078D4?logo=microsoftazure&logoColor=white)
![OpenTofu](https://img.shields.io/badge/IaC-OpenTofu_%2F_Terraform-FFDA18?logo=terraform&logoColor=black)
![Helm](https://img.shields.io/badge/Helm-v3_Chart-0F1689?logo=helm&logoColor=white)
![Argo CD](https://img.shields.io/badge/GitOps-Argo_CD-EF7B4D?logo=argo&logoColor=white)
![Kyverno](https://img.shields.io/badge/Admission-Kyverno-326CE5)
![Sigstore Cosign](https://img.shields.io/badge/Supply_Chain-Cosign_%2B_SBOM-4B32C3)
![Distroless](https://img.shields.io/badge/Container-Distroless_Static_NonRoot-2496ED)

</div>

---

> Multi-cloud infrastructure demo repos typically ship an end-of-life web sample, static service-principal secrets, root containers, and broken Azure Pipelines YAML.
> **`azure-zero-trust-aks`** replaces every weak link end to end: a **memory-safe Rust (`axum` + `tokio`) microservice** running as a statically linked binary on `gcr.io/distroless/static-debian12:nonroot`, provisioned onto a **private Azure AKS cluster** via modular **OpenTofu / Terraform**, bound to **Azure Key Vault RBAC via OIDC Workload Identity**, and guarded at admission time by **Kyverno + keyless Cosign signatures + Argo CD**.

---

## System Architecture

### Zero-Trust Control Plane, Supply Chain & AKS Runtime

```mermaid
flowchart TB
  subgraph CI["GitHub Actions Supply Chain"]
    RustCI["rust-ci: cargo fmt + clippy -D warnings + cargo test --locked"] --> Docker["Multi-Stage Musl Build -> Distroless Static (UID 65532)"]
    HelmIaC["helm-and-iac-scan: helm lint + Trivy SARIF/Gate"] --> Docker
    Docker --> TrivyImg["Trivy Container CVE Gate (0 HIGH/CRITICAL)"]
    TrivyImg --> Sign["Anchore SPDX SBOM + Keyless Sigstore Cosign"]
    Sign --> GHCR[("GHCR Immutable SHA")]
    Sign --> Promote["gitops-promote.yaml -> deploy/overlays/dev-values.yaml"]
  end

  subgraph Azure["Azure Private AKS Runtime (eastus2)"]
    Argo["Argo CD (Pull Sync + Self-Heal)"] -.->|"Syncs Helm Chart"| Promote
    Kyv["Kyverno Admission Gate (Cosign + Non-Root + Workload Identity)"] -.->|"Admits Pods"| Pod
    Traffic["ClusterIP / Ingress"] --> Pod["azure-zero-trust-api (Rust :8080, readOnlyRootFS)"]
    Pod -->|"OIDC Token Exchange"| Entra["Azure Workload Identity (UAMI)"]
    Entra -->|"Key Vault Secrets User (RBAC)"| KV[("Azure Key Vault (Private, Purge Protected)")]
    KV -->|"CSI Read-Only Mount"| Pod
    Prom["Prometheus ServiceMonitor"] -->|"/metrics (OpenMetrics)"| Pod
  end
```

### Graceful Drain & Key Vault CSI Readiness Lifecycle

```mermaid
sequenceDiagram
  participant Kubelet as Kubelet Probes
  participant API as azure-zero-trust-api (Rust)
  participant CSI as Secrets Store CSI (/mnt/secrets-store)

  Kubelet->>API: GET /healthz
  API-->>Kubelet: 200 OK {"status": "ok"}
  Kubelet->>API: GET /readyz
  API->>CSI: Read secret file metadata (never logged/returned)
  alt CSI Secret Missing or Empty
    API-->>Kubelet: 503 SERVICE_UNAVAILABLE {"status": "not_ready"}
  else CSI Secret Verified
    API-->>Kubelet: 200 OK {"status": "ready", "key_vault_csi": "verified"}
  end
  Note over API: SIGTERM received during rolling update
  API->>API: AtomicBool draining = true (service_draining = 1)
  Kubelet->>API: GET /readyz
  API-->>Kubelet: 503 SERVICE_UNAVAILABLE {"status": "draining"}
```

---

## Core Engineering Upgrades

| Layer | Legacy Anti-Pattern Replaced | Implemented Zero-Trust Control |
|---|---|---|
| **Service Runtime & Safety** | EOL `.NET Core 3.1` runtime & bloated OS packages | Async Rust ([`routes.rs`](apps/api/src/routes.rs), [`state.rs`](apps/api/src/state.rs), [`main.rs`](apps/api/src/main.rs)) with `SIGTERM` drain-aware `/readyz`, OpenMetrics `/metrics`, strict input policy enforcement (`run_as_user >= 1000`, pinned `@sha256:...`), and `readOnlyRootFilesystem` compatibility |
| **Container Minimalism** | Mutable tags + root containers + OS package CVEs | Multi-stage musl build ([`Dockerfile`](apps/api/Dockerfile)) copying only the stripped static executable onto `gcr.io/distroless/static-debian12:nonroot` (`UID 65532`) |
| **Identity & Secrets** | Static `ARM_CLIENT_SECRET` & plaintext Kubernetes Secrets | [`infra/modules/aks/main.tf`](infra/modules/aks/main.tf) binds `azurerm_federated_identity_credential` (`OIDC`) to the Pod ServiceAccount; [`infra/modules/security/main.tf`](infra/modules/security/main.tf) enforces Key Vault RBAC + `public_network_access_enabled = false` |
| **Network Segmentation** | Default flat VNet + open public control plane | [`infra/modules/network/main.tf`](infra/modules/network/main.tf) enforces explicit inbound deny rules; AKS runs with `private_cluster_enabled = true`, `local_account_disabled = true`, and Helm [`networkpolicy.yaml`](deploy/charts/zero-trust-api/templates/networkpolicy.yaml) |
| **Policy & Supply Chain** | Unverified images & broken multi-plan CI scripts | [`ci.yaml`](.github/workflows/ci.yaml) enforces `cargo fmt`, `clippy -D warnings`, `cargo test`, `helm lint`, Trivy IaC/image gates, SPDX SBOM, and keyless Cosign; [Kyverno policies](deploy/policies/kyverno-verify-cosign.yaml) verify signatures, non-root, and Workload Identity labels |

---

## Architecture Deep Dives

<details>
<summary><strong>1. Rust API Endpoints & Policy Guardrails</strong></summary>

- `GET /healthz`: Fast process liveness probe (`200 OK`).
- `GET /readyz`: Checks graceful shutdown `AtomicBool` drain flag (`503` while draining) and optionally verifies non-empty Azure Key Vault CSI mount at `$SECRETS_DIR/$REQUIRED_SECRET_FILE` without logging or exposing secret bytes.
- `GET /metrics`: Exposes OpenMetrics counters/histograms/gauges via `prometheus-client` (`http_requests_total`, `http_request_duration_seconds`, `workload_registrations_total`, `vault_secret_checks_total`, `service_draining`).
- `POST /api/v1/workloads` & `POST /api/v1/policies/verify`: Rejects non-root `run_as_user < 1000`, `:latest` or non-digest image references, and unverified Cosign payloads (`400` / `422`), enforcing `MAX_WORKLOADS` bounded concurrency via `tokio::sync::RwLock`.

</details>

<details>
<summary><strong>2. Repository Structure</strong></summary>

```text
azure-zero-trust-aks/
├── .github/workflows/
│   ├── ci.yaml                                  # fmt, clippy, cargo test, helm lint, Trivy, SBOM, Cosign
│   └── gitops-promote.yaml                      # Updates deploy/overlays/dev-values.yaml with tested SHA
├── apps/api/
│   ├── src/                                     # Rust modules: config, metrics, state, routes, lib, main
│   ├── tests/api_tests.rs                       # Axum oneshot HTTP tests (/healthz, /readyz, /metrics, admission)
│   ├── Cargo.toml & Cargo.lock                  # Locked Rust workspace dependencies
│   └── Dockerfile                               # Static musl builder -> distroless static nonroot (65532)
├── benchmarks/
│   └── k6-api-load.js                           # 200-VU load benchmark & latency threshold script
├── deploy/
│   ├── charts/zero-trust-api/                   # Helm v3 chart (Workload Identity SA, CSI, PDB, HPA, NetPol)
│   ├── overlays/dev-values.yaml                 # Argo CD Helm value overrides updated automatically
│   ├── gitops/argocd-app.yaml                   # Argo CD Application manifest
│   └── policies/                                # Kyverno ClusterPolicies (Cosign, non-root, workload identity)
├── docs/
│   ├── adr/                                     # ADR-001 (Workload Identity/CSI), ADR-002 (Distroless/Cosign)
│   └── runbooks/                                # Troubleshooting Key Vault CSI & rolling drain diagnostics
├── infra/                                       # Modular Azure OpenTofu/Terraform (network, security, aks)
└── Makefile                                     # Shortcuts for fmt, lint, test, release build, and k6 load test
```

</details>

---

## Verified Local Checks

| Check | Command | Observed Result |
|---|---|---|
| **Rust Format Check** | `cd apps/api && cargo fmt --check` | **Passed** (`exit 0`) |
| **Rust Linter (`clippy`)** | `cd apps/api && cargo clippy --all-targets --locked -- -D warnings` | **0 warnings, 0 errors** (`exit 0`) |
| **Rust Integration Tests** | `cd apps/api && cargo test --locked` | **3/3 tests passed** ([`api_tests.rs`](apps/api/tests/api_tests.rs)) |
| **Rust Release Binary** | `cd apps/api && cargo build --release --locked` | **Compiled cleanly** |
| **YAML Syntax & Hygiene** | Python `yaml.safe_load_all` across standalone manifests | **Valid YAML, 0 legacy traces** |

*(Note: `helm`, `tofu`/`terraform`, `trivy`, `docker`, and `k6` are executed via GitHub Actions CI or your target cluster rather than locally on this Windows host.)*

---

## Quickstart

```bash
# Verify Rust formatting, strict clippy lints, tests, and release build
make fmt
make lint
make test
make build

# Run the API locally (graceful drain + OpenMetrics + readiness)
make run
curl -s http://localhost:8080/readyz
curl -s http://localhost:8080/metrics
```

### Provision Azure Zero-Trust Infrastructure (OpenTofu / Terraform)

```bash
cd infra
cp terraform.tfvars.example terraform.tfvars
tofu init
tofu plan -out=tfplan
tofu apply tfplan
```

---

## Architecture Decision Records & Runbooks

- [ADR-001: Azure Workload Identity Federation & Key Vault CSI Readiness](docs/adr/001-workload-identity-and-keyvault-csi.md)
- [ADR-002: Static Rust Binary on Distroless Non-Root & Keyless Cosign Supply Chain](docs/adr/002-distroless-musl-rust-and-cosign.md)
- [Runbook: Key Vault CSI Readiness Failure & Graceful Drain Diagnostics](docs/runbooks/workload-identity-and-drain-troubleshooting.md)

---

## License

MIT License — see [`LICENSE`](LICENSE) for details.
