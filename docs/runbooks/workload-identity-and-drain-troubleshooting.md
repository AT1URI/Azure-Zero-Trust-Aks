# Runbook: Key Vault CSI Readiness Failure & Graceful Drain Diagnostics

## Symptom 1: `/readyz` Returns `503` (`key_vault_csi: "unavailable"`)
1. Inspect pod events and SecretProviderClass binding (`kubectl describe pod -n zero-trust-apps -l app.kubernetes.io/name=zero-trust-api`).
2. Verify ServiceAccount annotation `azure.workload.identity/client-id` matches Terraform output `workload_identity_client_id`.
3. Confirm Federated Identity Credential subject matches `system:serviceaccount:zero-trust-apps:azure-zero-trust-api`.
4. Confirm Key Vault RBAC role `Key Vault Secrets User` is assigned to the User Assigned Managed Identity.

## Symptom 2: Rolling Restart Drops Requests or `/readyz` Reports `draining`
1. Verify `SHUTDOWN_DRAIN_MS` is shorter than `terminationGracePeriodSeconds` (`15s`).
2. Inspect `service_draining` gauge and `http_requests_total` counters on `/metrics` during rollout.
