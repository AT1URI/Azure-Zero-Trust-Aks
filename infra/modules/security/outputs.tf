output "acr_id" {
  value = azurerm_container_registry.acr.id
}

output "acr_login_server" {
  value = azurerm_container_registry.acr.login_server
}

output "key_vault_id" {
  value = azurerm_key_vault.kv.id
}

output "key_vault_name" {
  value = azurerm_key_vault.kv.name
}

output "workload_identity_id" {
  value = azurerm_user_assigned_identity.api_workload.id
}

output "workload_identity_client_id" {
  value = azurerm_user_assigned_identity.api_workload.client_id
}

output "workload_identity_principal_id" {
  value = azurerm_user_assigned_identity.api_workload.principal_id
}
