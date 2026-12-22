resource "azurerm_log_analytics_workspace" "aks" {
  name                = "${var.name_prefix}-logs"
  location            = var.location
  resource_group_name = var.resource_group_name
  sku                 = "PerGB2018"
  retention_in_days   = 30
  tags                = var.tags
}

resource "azurerm_kubernetes_cluster" "aks" {
  name                             = "${var.name_prefix}-aks"
  location                         = var.location
  resource_group_name              = var.resource_group_name
  dns_prefix                       = "${var.name_prefix}-aks"
  kubernetes_version               = var.kubernetes_version
  private_cluster_enabled          = var.enable_private_cluster
  oidc_issuer_enabled              = true
  workload_identity_enabled        = true
  azure_policy_enabled             = true
  local_account_disabled           = true
  role_based_access_control_enabled = true

  default_node_pool {
    name                        = "system"
    vm_size                     = "Standard_D2s_v5"
    vnet_subnet_id              = var.aks_subnet_id
    auto_scaling_enabled        = true
    min_count                   = 2
    max_count                   = 5
    os_sku                      = "AzureLinux"
    temporary_name_for_rotation = "sysrot"
  }

  identity {
    type = "SystemAssigned"
  }

  azure_active_directory_role_based_access_control {
    azure_rbac_enabled = true
  }

  key_vault_secrets_provider {
    secret_rotation_enabled  = true
    secret_rotation_interval = "2m"
  }

  oms_agent {
    log_analytics_workspace_id = azurerm_log_analytics_workspace.aks.id
  }

  network_profile {
    network_plugin = "azure"
    network_policy = "azure"
  }

  tags = var.tags
}

resource "azurerm_role_assignment" "kubelet_acr_pull" {
  scope                = var.acr_id
  role_definition_name = "AcrPull"
  principal_id         = azurerm_kubernetes_cluster.aks.kubelet_identity[0].object_id
}

resource "azurerm_federated_identity_credential" "api_workload" {
  name                = "${var.name_prefix}-api-fic"
  resource_group_name = var.resource_group_name
  audience            = ["api://AzureADTokenExchange"]
  issuer              = azurerm_kubernetes_cluster.aks.oidc_issuer_url
  parent_id           = var.workload_identity_id
  subject             = "system:serviceaccount:${var.api_namespace}:${var.api_service_account}"
}
