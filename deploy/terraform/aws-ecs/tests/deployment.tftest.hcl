mock_provider "aws" {
  mock_data "aws_region" {
    defaults = { region = "us-west-2" }
  }
  mock_data "aws_partition" {
    defaults = { partition = "aws" }
  }
}

variables {
  cluster_arn       = "arn:aws:ecs:us-west-2:123456789012:cluster/e6paint"
  vpc_id            = "vpc-0123456789abcdef0"
  public_subnet_ids = ["subnet-0123456789abcdef0", "subnet-0123456789abcdef1"]
  task_subnet_ids   = ["subnet-0123456789abcdef2"]
  hostname          = "board.example.com"
  certificate_arn   = "arn:aws:acm:us-west-2:123456789012:certificate/00000000-0000-0000-0000-000000000001"
  web_image         = "registry.example.com/e6paint-web:check"
}

run "external_relay" {
  command = plan
  variables {
    external_relay_url = "https://relay.example.com"
  }
  assert {
    condition     = length(aws_ecs_service.relay) == 0 && aws_ecs_service.web.launch_type == "FARGATE"
    error_message = "External-relay deployments should only run the web service."
  }
  assert {
    condition     = jsondecode(aws_ecs_task_definition.web.container_definitions)[0].environment[0].value == "https://relay.example.com"
    error_message = "The frontend should advertise the configured relay."
  }
}

run "fixed_host_relay" {
  command = plan
  variables {
    relay = {
      image           = "registry.example.com/e6paint-relay:check"
      ec2_instance_id = "i-0123456789abcdef0"
      subnet_id       = "subnet-0123456789abcdef2"
      host_data_path  = "/mnt/rooms"
    }
  }
  assert {
    condition = (
      aws_ecs_service.relay[0].desired_count == 1 &&
      aws_ecs_service.relay[0].launch_type == "EC2" &&
      aws_ecs_service.relay[0].deployment_maximum_percent == 100 &&
      one(aws_ecs_service.relay[0].placement_constraints).expression == "ec2InstanceId == i-0123456789abcdef0"
    )
    error_message = "Relay upgrades must stop the previous task and stay on the designated instance."
  }
  assert {
    condition = (
      one(aws_ecs_task_definition.relay[0].volume).host_path == "/mnt/rooms" &&
      jsondecode(aws_ecs_task_definition.relay[0].container_definitions)[0].environment[0].value == "1" &&
      jsondecode(aws_ecs_task_definition.web.container_definitions)[0].environment[0].value == "self"
    )
    error_message = "The relay needs the host volume marker and the frontend should use the HTTPS load balancer for sync."
  }
}

run "missing_relay" {
  command         = plan
  expect_failures = [aws_ecs_task_definition.web]
}
