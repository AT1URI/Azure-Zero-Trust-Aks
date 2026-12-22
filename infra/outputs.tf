output "resource_group_name" {
  value = azurerm_resource_group.platform.name
}

output "aks_cluster_name" {
  value = module.aks.cluster_name
}

output "aks_oidc_issuer_url" {
  value = module.aks.oidc_issuer_url
}

output "acr_login_server" {
  value = module.security.acr_login_server
}

output "key_vault_name" {
  value = module.security.key_vault_name
}

output "workload_identity_client_id" {
  value = module.security.workload_identity_client_id
}
