mock_provider "google" {}

variables {
  project_id            = "example-deploy-project"
  region                = "us-central1"
  web_image             = "us-central1-docker.pkg.dev/example-deploy-project/e6paint/web:check"
  relay_url             = "https://relay.example.com"
  service_account_email = "e6paint@example-deploy-project.iam.gserviceaccount.com"
}

run "external_relay" {
  command = plan
  assert {
    condition = (
      one(one(google_cloud_run_v2_service.web.template).containers).image == var.web_image &&
      one(one(one(google_cloud_run_v2_service.web.template).containers).env).value == var.relay_url &&
      length(one(google_cloud_run_v2_service.web.template).volumes) == 0
    )
    error_message = "Cloud Run should deploy the web image and use an HTTPS relay outside the service."
  }
}

run "insecure_relay" {
  command = plan
  variables {
    relay_url = "http://relay.example.com"
  }
  expect_failures = [var.relay_url]
}
