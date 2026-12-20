data "aws_region" "current" {}
data "aws_partition" "current" {}

locals {
  relay_enabled = var.relay != null
  targets       = merge({ web = 8080 }, local.relay_enabled ? { relay = 8480 } : {})
}

resource "aws_security_group" "alb" {
  name_prefix = "${var.name}-alb-"
  vpc_id      = var.vpc_id
  description = "Public e6paint HTTP and HTTPS listener"
}

resource "aws_security_group" "tasks" {
  name_prefix = "${var.name}-tasks-"
  vpc_id      = var.vpc_id
  description = "e6paint tasks reachable from the application load balancer"
}

resource "aws_vpc_security_group_ingress_rule" "public" {
  for_each = {
    for pair in setproduct(var.ingress_cidrs, [80, 443]) :
    "${pair[0]}:${pair[1]}" => { cidr = pair[0], port = pair[1] }
  }

  security_group_id = aws_security_group.alb.id
  cidr_ipv4         = each.value.cidr
  ip_protocol       = "tcp"
  from_port         = each.value.port
  to_port           = each.value.port
}

resource "aws_vpc_security_group_ingress_rule" "tasks" {
  for_each = local.targets

  security_group_id            = aws_security_group.tasks.id
  referenced_security_group_id = aws_security_group.alb.id
  ip_protocol                  = "tcp"
  from_port                    = each.value
  to_port                      = each.value
}

resource "aws_vpc_security_group_egress_rule" "alb" {
  for_each = local.targets

  security_group_id            = aws_security_group.alb.id
  referenced_security_group_id = aws_security_group.tasks.id
  ip_protocol                  = "tcp"
  from_port                    = each.value
  to_port                      = each.value
}

resource "aws_vpc_security_group_egress_rule" "tasks" {
  security_group_id = aws_security_group.tasks.id
  cidr_ipv4         = "0.0.0.0/0"
  ip_protocol       = "-1"
}

resource "aws_lb" "web" {
  name               = "${var.name}-alb"
  internal           = false
  load_balancer_type = "application"
  subnets            = var.public_subnet_ids
  security_groups    = [aws_security_group.alb.id]
  idle_timeout       = 120
}

resource "aws_lb_target_group" "service" {
  for_each = local.targets

  name        = "${var.name}-${each.key}"
  port        = each.value
  protocol    = "HTTP"
  target_type = "ip"
  vpc_id      = var.vpc_id

  health_check {
    path = "/healthz"
  }
}

resource "aws_lb_listener" "http" {
  load_balancer_arn = aws_lb.web.arn
  port              = 80
  protocol          = "HTTP"

  default_action {
    type = "redirect"
    redirect {
      protocol    = "HTTPS"
      port        = "443"
      status_code = "HTTP_301"
    }
  }
}

resource "aws_lb_listener" "https" {
  load_balancer_arn = aws_lb.web.arn
  port              = 443
  protocol          = "HTTPS"
  certificate_arn   = var.certificate_arn
  ssl_policy        = "ELBSecurityPolicy-TLS13-1-2-2021-06"

  default_action {
    type             = "forward"
    target_group_arn = aws_lb_target_group.service["web"].arn
  }
}

resource "aws_lb_listener_rule" "relay" {
  count = local.relay_enabled ? 1 : 0

  listener_arn = aws_lb_listener.https.arn
  priority     = 10

  action {
    type             = "forward"
    target_group_arn = aws_lb_target_group.service["relay"].arn
  }

  condition {
    path_pattern {
      values = ["/rooms", "/ws/*"]
    }
  }
}

resource "aws_iam_role" "execution" {
  name_prefix = "${var.name}-ecs-"
  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Action    = "sts:AssumeRole"
      Principal = { Service = "ecs-tasks.amazonaws.com" }
    }]
  })
}

resource "aws_iam_role_policy_attachment" "execution" {
  role       = aws_iam_role.execution.name
  policy_arn = "arn:${data.aws_partition.current.partition}:iam::aws:policy/service-role/AmazonECSTaskExecutionRolePolicy"
}

resource "aws_cloudwatch_log_group" "service" {
  for_each = local.targets

  name              = "/ecs/${var.name}/${each.key}"
  retention_in_days = 30
}

resource "aws_ecs_task_definition" "web" {
  family                   = "${var.name}-web"
  requires_compatibilities = ["FARGATE"]
  network_mode             = "awsvpc"
  execution_role_arn       = aws_iam_role.execution.arn
  cpu                      = 256
  memory                   = 512

  container_definitions = jsonencode([{
    name         = "web"
    image        = var.web_image
    essential    = true
    portMappings = [{ containerPort = 8080 }]
    environment = [{
      name  = "E6PAINT_PUBLIC_RELAY_URL"
      value = local.relay_enabled ? "self" : var.external_relay_url
    }]
    logConfiguration = {
      logDriver = "awslogs"
      options = {
        awslogs-group         = aws_cloudwatch_log_group.service["web"].name
        awslogs-region        = data.aws_region.current.region
        awslogs-stream-prefix = "web"
      }
    }
  }])

  lifecycle {
    precondition {
      condition     = local.relay_enabled != (var.external_relay_url != null)
      error_message = "Supply exactly one relay source: relay or external_relay_url."
    }
  }
}

resource "aws_ecs_task_definition" "relay" {
  count = local.relay_enabled ? 1 : 0

  family                   = "${var.name}-relay"
  requires_compatibilities = ["EC2"]
  network_mode             = "awsvpc"
  execution_role_arn       = aws_iam_role.execution.arn
  cpu                      = 512
  memory                   = 1024

  volume {
    name      = "room-data"
    host_path = var.relay.host_data_path
  }

  container_definitions = jsonencode([{
    name                   = "relay"
    image                  = var.relay.image
    essential              = true
    readonlyRootFilesystem = true
    portMappings           = [{ containerPort = 8480 }]
    mountPoints = [{
      sourceVolume  = "room-data"
      containerPath = "/var/lib/e6paint"
      readOnly      = false
    }]
    environment = [{ name = "E6PAINT_REQUIRE_VOLUME_MARKER", value = "1" }]
    logConfiguration = {
      logDriver = "awslogs"
      options = {
        awslogs-group         = aws_cloudwatch_log_group.service["relay"].name
        awslogs-region        = data.aws_region.current.region
        awslogs-stream-prefix = "relay"
      }
    }
  }])
}

resource "aws_ecs_service" "web" {
  name            = "${var.name}-web"
  cluster         = var.cluster_arn
  task_definition = aws_ecs_task_definition.web.arn
  launch_type     = "FARGATE"
  desired_count   = var.web_replicas

  deployment_circuit_breaker {
    enable   = true
    rollback = true
  }

  network_configuration {
    subnets          = var.task_subnet_ids
    security_groups  = [aws_security_group.tasks.id]
    assign_public_ip = var.assign_public_ip
  }

  load_balancer {
    target_group_arn = aws_lb_target_group.service["web"].arn
    container_name   = "web"
    container_port   = 8080
  }

  depends_on = [aws_lb_listener.https, aws_iam_role_policy_attachment.execution]
}

resource "aws_ecs_service" "relay" {
  count = local.relay_enabled ? 1 : 0

  name                               = "${var.name}-relay"
  cluster                            = var.cluster_arn
  task_definition                    = aws_ecs_task_definition.relay[0].arn
  launch_type                        = "EC2"
  desired_count                      = 1
  deployment_minimum_healthy_percent = 0
  deployment_maximum_percent         = 100

  deployment_circuit_breaker {
    enable   = true
    rollback = true
  }

  placement_constraints {
    type       = "memberOf"
    expression = "ec2InstanceId == ${var.relay.ec2_instance_id}"
  }

  network_configuration {
    subnets         = [var.relay.subnet_id]
    security_groups = [aws_security_group.tasks.id]
  }

  load_balancer {
    target_group_arn = aws_lb_target_group.service["relay"].arn
    container_name   = "relay"
    container_port   = 8480
  }

  depends_on = [aws_lb_listener_rule.relay, aws_iam_role_policy_attachment.execution]
}

output "url" {
  description = "HTTPS URL for the e6paint web editor after DNS is configured."
  value       = "https://${var.hostname}"
}

output "load_balancer" {
  description = "DNS name and hosted zone for the public ALB alias."
  value = {
    dns_name = aws_lb.web.dns_name
    zone_id  = aws_lb.web.zone_id
  }
}
