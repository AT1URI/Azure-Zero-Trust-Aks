# ADR-002: Static Rust Binary on Distroless Non-Root & Keyless Cosign Supply Chain

## Context
High-level language base images bundle package managers and dynamic OS libraries that regularly trigger container CVEs and inflate image sizes.

## Decision
1. Compile `azure-zero-trust-api` as a statically linked musl binary (`rust:1-alpine` builder) and copy only the stripped executable onto `gcr.io/distroless/static-debian12:nonroot` (`UID 65532`).
2. Pair `readOnlyRootFilesystem: true` and `capabilities.drop: ["ALL"]` with keyless Sigstore Cosign signing in GitHub Actions and Kyverno admission verification (`verifyImages`, `require-non-root`, `disallow-latest`).
