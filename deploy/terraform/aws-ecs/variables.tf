variable "name" {
  description = "Prefix for load balancer, tasks and logs."
  type        = string
  default     = "e6paint"
  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{0,22}[a-z0-9]$", var.name))
    error_message = "Use 2–24 lowercase letters, digits or hyphens, beginning with a letter."
  }
}

variable "cluster_arn" {
  description = "Existing ECS cluster ARN. An integrated relay also needs a registered EC2 container instance."
  type        = string
}

variable "vpc_id" {
  description = "VPC that contains the public load balancer and ECS tasks."
  type        = string
}

variable "public_subnet_ids" {
  description = "Internet-routed subnets for the application load balancer, in at least two Availability Zones."
  type        = list(string)
  validation {
    condition     = length(distinct(var.public_subnet_ids)) >= 2
    error_message = "The load balancer needs at least two public subnets."
  }
}

variable "task_subnet_ids" {
  description = "Subnets for web tasks. They need egress to the registry and CloudWatch."
  type        = list(string)
  validation {
    condition     = length(var.task_subnet_ids) > 0
    error_message = "Supply at least one ECS task subnet."
  }
}

variable "hostname" {
  description = "Public DNS hostname covered by certificate_arn."
  type        = string
  validation {
    condition     = can(regex("^[a-zA-Z0-9][a-zA-Z0-9.-]*$", var.hostname))
    error_message = "hostname must be a DNS name without a scheme, port or path."
  }
}

variable "certificate_arn" {
  description = "Existing ACM certificate ARN for the HTTPS listener, in the load balancer region."
  type        = string
}

variable "web_image" {
  description = "Web runtime image. Prefer a digest."
  type        = string
  validation {
    condition     = length(trimspace(var.web_image)) > 0
    error_message = "Set web_image to a published e6paint web image."
  }
}

variable "web_replicas" {
  description = "Stateless Fargate frontend task count."
  type        = number
  default     = 2
  validation {
    condition     = var.web_replicas >= 1 && var.web_replicas == floor(var.web_replicas)
    error_message = "web_replicas must be a positive integer."
  }
}

variable "assign_public_ip" {
  description = "Give Fargate web tasks public addresses when their subnets use direct internet egress."
  type        = bool
  default     = false
}

variable "ingress_cidrs" {
  description = "IPv4 CIDRs allowed to reach the HTTPS service and HTTP redirect."
  type        = set(string)
  default     = ["0.0.0.0/0"]
}

variable "external_relay_url" {
  description = "HTTPS origin of a separate relay. Supply this or the relay object."
  type        = string
  default     = null
  validation {
    condition     = var.external_relay_url == null ? true : can(regex("^https://[a-zA-Z0-9][a-zA-Z0-9.-]*(:[0-9]{1,5})?$", var.external_relay_url))
    error_message = "Set external_relay_url to an HTTPS origin without a path or trailing slash."
  }
}

variable "relay" {
  description = "A single EC2-backed relay. The specified host path must be on a separately retained local block volume."
  type = object({
    image           = string
    ec2_instance_id = string
    subnet_id       = string
    host_data_path  = string
  })
  default = null
  validation {
    condition = var.relay == null ? true : (
      length(trimspace(var.relay.image)) > 0 &&
      can(regex("^i-[a-f0-9]+$", var.relay.ec2_instance_id)) &&
      can(regex("^/[a-zA-Z0-9._/-]+$", var.relay.host_data_path))
    )
    error_message = "The relay needs an image, a valid EC2 instance ID and an absolute non-root data path."
  }
}
