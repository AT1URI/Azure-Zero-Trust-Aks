variable "project_name" {
  type        = string
  description = "Workload prefix used across Azure resources"
  default     = "az-zt-aks"
}

variable "environment" {
  type        = string
  description = "Deployment environment (dev, staging, prod)"
  default     = "dev"
}

variable "location" {
  type        = string
  description = "Azure region"
  default     = "eastus2"
}

variable "kubernetes_version" {
  type        = string
  description = "AKS control plane version"
  default     = "1.31"
}

variable "vnet_cidr" {
  type        = string
  description = "CIDR block for the AKS virtual network"
  default     = "10.40.0.0/16"
}

variable "aks_subnet_cidr" {
  type        = string
  description = "CIDR block for AKS nodes and pods"
  default     = "10.40.0.0/20"
}

variable "private_endpoints_subnet_cidr" {
  type        = string
  description = "CIDR block for Azure Private Endpoints"
  default     = "10.40.16.0/24"
}

variable "enable_private_cluster" {
  type        = bool
  description = "Enable private AKS API server endpoint"
  default     = true
}

variable "api_namespace" {
  type        = string
  description = "Kubernetes namespace hosting the Workload Identity ServiceAccount"
  default     = "zero-trust-apps"
}

variable "api_service_account" {
  type        = string
  description = "Kubernetes ServiceAccount name bound via Federated Identity"
  default     = "azure-zero-trust-api"
}
