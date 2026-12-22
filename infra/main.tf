locals {
  name_prefix = "${var.project_name}-${var.environment}"
  tags = {
    project     = var.project_name
    environment = var.environment
    managed_by  = "opentofu"
  }
}

resource "azurerm_resource_group" "platform" {
  name     = "${local.name_prefix}-rg"
  location = var.location
  tags     = local.tags
}

module "network" {
  source = "./modules/network"

  name_prefix                   = local.name_prefix
  location                      = azurerm_resource_group.platform.location
  resource_group_name           = azurerm_resource_group.platform.name
  vnet_cidr                     = var.vnet_cidr
  aks_subnet_cidr               = var.aks_subnet_cidr
  private_endpoints_subnet_cidr = var.private_endpoints_subnet_cidr
  tags                          = local.tags
}

module "security" {
  source = "./modules/security"

  name_prefix         = local.name_prefix
  location            = azurerm_resource_group.platform.location
  resource_group_name = azurerm_resource_group.platform.name
  environment         = var.environment
  tags                = local.tags
}

module "aks" {
  source = "./modules/aks"

  name_prefix             = local.name_prefix
  location                = azurerm_resource_group.platform.location
  resource_group_name     = azurerm_resource_group.platform.name
  kubernetes_version      = var.kubernetes_version
  aks_subnet_id           = module.network.aks_subnet_id
  enable_private_cluster  = var.enable_private_cluster
  acr_id                  = module.security.acr_id
  key_vault_id            = module.security.key_vault_id
  workload_identity_id    = module.security.workload_identity_id
  workload_identity_pid   = module.security.workload_identity_principal_id
  api_namespace           = var.api_namespace
  api_service_account     = var.api_service_account
  tags                    = local.tags
}
