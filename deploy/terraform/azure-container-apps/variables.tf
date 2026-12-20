variable "name" {
  description = "Azure Container App name within the environment."
  type        = string
  default     = "e6paint"
}

variable "resource_group_name" {
  description = "Resource group for the container app."
  type        = string
}

variable "environment_id" {
  description = "ID of an existing Container Apps environment with public ingress."
  type        = string
}

variable "web_image" {
  description = "Web runtime image accessible to Container Apps. Prefer a digest."
  type        = string
  validation {
    condition     = length(trimspace(var.web_image)) > 0
    error_message = "Set web_image to a published e6paint web image."
  }
}

variable "relay_url" {
  description = "HTTPS origin of an independently deployed durable relay."
  type        = string
  validation {
    condition     = can(regex("^https://[a-zA-Z0-9][a-zA-Z0-9.-]*(:[0-9]{1,5})?$", var.relay_url))
    error_message = "Set relay_url to an HTTPS origin without a path or trailing slash."
  }
}

variable "registry" {
  description = "Optional private Azure Container Registry and an identity with permission to pull from it."
  type = object({
    server      = string
    identity_id = string
  })
  default = null
}

variable "max_replicas" {
  description = "Stateless frontend replica limit."
  type        = number
  default     = 3
  validation {
    condition     = var.max_replicas >= 1 && var.max_replicas == floor(var.max_replicas)
    error_message = "max_replicas must be a positive integer."
  }
}
