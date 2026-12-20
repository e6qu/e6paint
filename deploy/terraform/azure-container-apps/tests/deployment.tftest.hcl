mock_provider "azurerm" {}

variables {
  resource_group_name = "example"
  environment_id      = "/subscriptions/00000000-0000-0000-0000-000000000001/resourceGroups/example/providers/Microsoft.App/managedEnvironments/e6paint"
  web_image           = "example.azurecr.io/e6paint-web:check"
  relay_url           = "https://relay.example.com"
}

run "external_relay" {
  command = plan
  assert {
    condition = (
      one(azurerm_container_app.web.ingress).allow_insecure_connections == false &&
      one(one(one(azurerm_container_app.web.template).container).env).value == var.relay_url &&
      length(one(azurerm_container_app.web.template).volume) == 0
    )
    error_message = "Azure Container Apps should serve the web editor over HTTPS and connect to a separate durable relay."
  }
}

run "private_registry" {
  command = plan
  variables {
    registry = {
      server      = "example.azurecr.io"
      identity_id = "/subscriptions/00000000-0000-0000-0000-000000000001/resourceGroups/example/providers/Microsoft.ManagedIdentity/userAssignedIdentities/e6paint"
    }
  }
  assert {
    condition     = one(azurerm_container_app.web.registry).identity == var.registry.identity_id
    error_message = "Private registry authentication should use the configured managed identity."
  }
}
