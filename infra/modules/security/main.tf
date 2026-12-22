data "azurerm_client_config" "current" {}

locals {
  sanitized_prefix = replace(lower(var.name_prefix), "/[^a-z0-9]/", "")
}

resource "azurerm_container_registry" "acr" {
  name                          = "${local.sanitized_prefix}acr"
  resource_group_name           = var.resource_group_name
  location                      = var.location
  sku                           = "Premium"
  admin_enabled                 = false
  public_network_access_enabled = false
  anonymous_pull_enabled        = false
  zone_redundancy_enabled       = var.environment == "prod"
  tags                          = var.tags
}

resource "azurerm_key_vault" "kv" {
  name                          = "${substr(local.sanitized_prefix, 0, min(length(local.sanitized_prefix), 18))}kv"
  location                      = var.location
  resource_group_name           = var.resource_group_name
  tenant_id                     = data.azurerm_client_config.current.tenant_id
  sku_name                      = "standard"
  rbac_authorization_enabled    = true
  purge_protection_enabled      = true
  soft_delete_retention_days    = 7
  public_network_access_enabled = false

  network_acls {
    default_action = "Deny"
    bypass         = "AzureServices"
  }

  tags = var.tags
}

resource "azurerm_user_assigned_identity" "api_workload" {
  name                = "${var.name_prefix}-api-uami"
  location            = var.location
  resource_group_name = var.resource_group_name
  tags                = var.tags
}

resource "azurerm_role_assignment" "kv_secrets_user" {
  scope                = azurerm_key_vault.kv.id
  role_definition_name = "Key Vault Secrets User"
  principal_id         = azurerm_user_assigned_identity.api_workload.principal_id
}
