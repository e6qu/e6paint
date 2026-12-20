variable "project_id" {
  description = "Google Cloud project with the Cloud Run API enabled."
  type        = string
}

variable "region" {
  description = "Cloud Run region."
  type        = string
}

variable "name" {
  description = "Cloud Run service name."
  type        = string
  default     = "e6paint"
}

variable "web_image" {
  description = "Web runtime image in a registry accessible to Cloud Run. Prefer a digest."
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

variable "service_account_email" {
  description = "Runtime service account. Use a dedicated account without unnecessary project permissions."
  type        = string
}

variable "max_instances" {
  description = "Stateless frontend instance limit."
  type        = number
  default     = 3
  validation {
    condition     = var.max_instances >= 1 && var.max_instances == floor(var.max_instances)
    error_message = "max_instances must be a positive integer."
  }
}

variable "deletion_protection" {
  description = "Prevent accidental Terraform removal of the frontend service."
  type        = bool
  default     = true
}
