# ADR-001: Azure Workload Identity Federation & Key Vault CSI Readiness

## Context
Legacy AKS integrations rely on static service principal credentials (`AZURE_CLIENT_SECRET`), Pod Identity v1, or Kubernetes `Secret` objects synced from plaintext files in Git.

## Decision
1. Enable OIDC Issuer and Workload Identity on AKS alongside `azurerm_federated_identity_credential` bound specifically to `system:serviceaccount:zero-trust-apps:azure-zero-trust-api`.
2. Enable Azure Key Vault with RBAC authorization (`Key Vault Secrets User` scoped to the User Assigned Managed Identity), `public_network_access_enabled = false`, and purge protection.
3. Mount secrets read-only via Secrets Store CSI Driver and validate mount presence inside Rust `/readyz` without ever logging or returning secret contents.
