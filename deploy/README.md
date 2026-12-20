# Deploy e6paint

| Target | Web editor | Multiplayer relay |
| --- | --- | --- |
| [AWS ECS](#aws-ecs) | Fargate behind an HTTPS load balancer | Optional single ECS task on a designated EC2 instance with a retained EBS volume, or an external relay |
| [Google Cloud Run](#google-cloud-run) | Cloud Run v2 service | External HTTPS relay |
| [Azure Container Apps](#azure-container-apps) | Container App with external HTTPS ingress | External HTTPS relay |
| [Kubernetes](#kubernetes-with-helm) | Helm Deployment with optional Ingress | One pod on local or block storage, or an external relay |
| [Linux VM](#linux-vm-with-ansible) | Caddy with automatic HTTPS | One Podman container on the VM's persistent filesystem |

The relay uses SQLite WAL and expects a single process attached to a persistent local filesystem. For Cloud Run and Azure Container Apps, run the web editor on the container service and deploy the relay using the VM or Helm instructions. Cloud Run's writable storage is disposable, and Azure Files and Cloud Run's persistent file mounts are network storage. ECS-managed EBS volumes for service tasks are deleted on task termination. [SQLite WAL](https://www.sqlite.org/wal.html) · [Cloud Run storage](https://docs.cloud.google.com/run/docs/overview/what-is-cloud-run) · [Azure storage mounts](https://learn.microsoft.com/en-us/azure/container-apps/storage-mounts) · [ECS EBS volume lifecycle](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/ebs-volumes.html)

## Build the images

Build the web distribution and a Linux relay binary on a Linux host or runner matching the target architecture. Use Linux AMD64 for the cloud examples.

```sh
cargo install --locked trunk --version 0.21.14
cargo install --locked wasm-bindgen-cli --version 0.2.129
(cd crates/app && trunk build --release --public-url /)
cargo build --locked --release -p e6-relay

deploy/images/build.sh registry.example.com/e6paint-web:1.0.0 registry.example.com/e6paint-relay:1.0.0
deploy/images/smoke.sh registry.example.com/e6paint-web:1.0.0 registry.example.com/e6paint-relay:1.0.0

docker push registry.example.com/e6paint-web:1.0.0
docker push registry.example.com/e6paint-relay:1.0.0
```

The build script uses Docker Buildx by default. Use `E6PAINT_CONTAINER_ENGINE=podman` with a Podman engine that supports named build contexts. The script accepts optional paths to the web distribution and Linux relay binary after the two image names. Use a digest in deployment configuration for an immutable image reference.
For Terraform, call the relevant module from a root configuration with the cloud provider configured, then run `terraform init` and `terraform plan` in that root.

The web image listens on port 8080 by default, serves `/healthz`, and generates client configuration at startup. Set `E6PAINT_PUBLIC_RELAY_URL` to an external public HTTPS origin or to `self` when the deployment routes `/rooms` and `/ws/*` on the editor's origin. When Caddy handles that routing, set `E6PAINT_RELAY_UPSTREAM` to the relay's internal HTTP origin. Cloud Run supplies its usual `PORT` environment variable.

The relay listens on port 8480 and keeps `relay.db` and its sidecars under `/var/lib/e6paint`. The image runs as UID and GID 10001, requires a mounted data filesystem, and rejects common shared and volatile filesystems. Provision the mount before starting the service.

## AWS ECS

Use [`terraform/aws-ecs`](terraform/aws-ecs). Provide an existing ECS cluster, VPC, an ACM certificate in the same region, and public subnets in two Availability Zones. Task subnets need egress to the image registry and CloudWatch Logs. Point your site's DNS alias at the `load_balancer` output and open the `url` output.

```hcl
module "board" {
  source            = "../../deploy/terraform/aws-ecs"
  name              = "e6paint"
  cluster_arn       = aws_ecs_cluster.main.arn
  vpc_id            = var.vpc_id
  public_subnet_ids = var.public_subnet_ids
  task_subnet_ids   = var.private_subnet_ids
  hostname          = "board.example.com"
  certificate_arn   = var.certificate_arn
  web_image         = "registry.example.com/e6paint-web:1.0.0"
  external_relay_url = "https://relay.example.com"
}
```

To run the relay on ECS, replace `external_relay_url` with this object.

```hcl
relay = {
  image           = "registry.example.com/e6paint-relay:1.0.0"
  ec2_instance_id = "i-0123456789abcdef0"
  subnet_id       = "subnet-0123456789abcdef0"
  host_data_path  = "/mnt/e6paint-rooms"
}
```

Register that instance with the existing ECS cluster and supply a subnet in the instance's Availability Zone. Provision and mount a retained EBS volume on the instance, for example as an ext4 filesystem. Ensure the volume mounts at boot. After verifying the mount, grant UID and GID 10001 write access and create the marker on the mounted filesystem.

```sh
mountpoint -q /mnt/e6paint-rooms &&
  sudo chown 10001:10001 /mnt/e6paint-rooms &&
  sudo install -o 10001 -g 10001 -m 0440 /dev/null /mnt/e6paint-rooms/.e6paint-volume
```

The ECS relay stops the old task before starting a replacement and pins placement to the instance ID. If the instance must be replaced, attach and mount the retained EBS volume on the replacement before changing the instance ID and subnet. The relay refuses a mount without the marker, including an empty host directory created when the disk is unavailable. ALB routes WebSockets and room creation to the relay while the frontend can run several Fargate tasks. [ECS placement expressions](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/cluster-query-language.html)

## Google Cloud Run

Use [`terraform/google-cloud-run`](terraform/google-cloud-run). Enable the Cloud Run API, publish the AMD64 web image to a registry Cloud Run can pull from, and provide a runtime service account. The module grants public invocation to the static editor. The existing relay URL must be reachable over HTTPS by each participant's browser.

```hcl
module "board" {
  source                = "../../deploy/terraform/google-cloud-run"
  project_id            = "example-deploy-project"
  region                = "us-central1"
  web_image             = "us-central1-docker.pkg.dev/example-deploy-project/e6paint/web:1.0.0"
  relay_url             = "https://relay.example.com"
  service_account_email = "e6paint@example-deploy-project.iam.gserviceaccount.com"
}
```

Open the `url` output. Cloud Run deletion protection defaults to enabled. [Cloud Run public access](https://docs.cloud.google.com/run/docs/authenticating/public)

## Azure Container Apps

Use [`terraform/azure-container-apps`](terraform/azure-container-apps) with an existing Container Apps environment that allows external ingress. Set the AzureRM provider subscription and enable the required Azure providers. The app uses the environment's HTTPS hostname, returned as `url`.

```hcl
module "board" {
  source             = "../../deploy/terraform/azure-container-apps"
  resource_group_name = azurerm_resource_group.platform.name
  environment_id     = azurerm_container_app_environment.platform.id
  web_image          = "example.azurecr.io/e6paint-web:1.0.0"
  relay_url          = "https://relay.example.com"

  registry = {
    server      = "example.azurecr.io"
    identity_id = azurerm_user_assigned_identity.web.id
  }
}
```

For a private Azure Container Registry, grant the identity permission to pull the image. Omit `registry` for a public image. [Azure Container Apps ingress](https://learn.microsoft.com/en-us/azure/container-apps/ingress-overview) · [Managed identity image pulls](https://learn.microsoft.com/en-us/azure/container-apps/managed-identity-image-pull)

## Kubernetes with Helm

Use Kubernetes 1.29+ and [`helm/e6paint`](helm/e6paint). Supply a storage class that provisions a filesystem on a block device or a pre-existing claim backed by persistent local storage. The default `ReadWriteOncePod` access mode needs a CSI driver that supports it. For a compatible single-node local volume, set `relay.persistence.accessMode=ReadWriteOnce` and keep the relay at one replica.

```sh
helm upgrade --install board deploy/helm/e6paint --namespace e6paint --create-namespace \
  --set web.image=registry.example.com/e6paint-web:1.0.0 \
  --set relay.image=registry.example.com/e6paint-relay:1.0.0 \
  --set relay.persistence.storageClass=block-storage \
  --set ingress.enabled=true --set ingress.className=public \
  --set ingress.host=board.example.com --set ingress.tlsSecretName=board-tls
```

Replace `public` with your ingress class, point DNS at its controller, and provide the TLS secret. The ingress controller must pass WebSocket upgrades and keep long-lived connections open. For localhost testing, omit the ingress options and follow the chart's port-forward note. For an external relay, set `relay.enabled=false` and `relay.externalUrl=https://relay.example.com` and omit the relay image and storage settings.

The chart uses a single relay replica with a `Recreate` strategy and retains its generated PVC on uninstall. An existing claim is managed independently. [Kubernetes persistent-volume access modes](https://kubernetes.io/docs/concepts/storage/persistent-volumes/#access-modes)

## Linux VM with Ansible

Use [`ansible/site.yml`](ansible/site.yml) on Ubuntu 24.04+ or Debian 13+ with systemd. The playbook installs Podman, sets up Quadlet services, and checks the public HTTPS endpoint and the relay database. Point public DNS at the VM and allow inbound TCP ports 80 and 443 for Caddy TLS. The relay port stays on the container network.

Copy [`ansible/inventory/example.yml`](ansible/inventory/example.yml) and set the SSH host, login, public domain and both image references. For private images, authenticate Podman for the root account on the VM before running the playbook.

```sh
ansible-playbook -i inventory.yml deploy/ansible/site.yml
```

The default VM data root is `/var/lib/e6paint`. Set `e6paint_data_root` in inventory to override it, and place the directory on persistent storage before the first deployment. The playbook updates changed unit files and restarts the services in order. Change image references to upgrade. Caddy stores its certificate data under the same retained directory. [Podman Quadlet](https://docs.podman.io/en/stable/markdown/podman-systemd.unit.5.html) · [Caddy automatic HTTPS](https://caddyserver.com/docs/automatic-https)

## Back up and verify

Run `e6-relay backup NEW_FILE` while the relay serves rooms. SQLite takes a consistent snapshot of committed edits, including edits still in the WAL. Choose a new filename for each backup and copy it to separate private storage. Room credentials and documents are in the backup. [SQLite live snapshots](https://www.sqlite.org/lang_vacuum.html#vacuuminto)

On the Ansible VM, this command uses the default data root.

```sh
sudo podman exec e6paint-relay e6-relay backup /var/lib/e6paint/rooms-2026-12-20.db
```

The host file is `/var/lib/e6paint/rooms/rooms-2026-12-20.db`. On Kubernetes, run the same `e6-relay backup` command via `kubectl exec` in the relay container, then export the backup from the PVC. With a native relay binary, set `E6PAINT_RELAY_DB` to the live database path.

Run `e6-relay restore BACKUP_FILE` with a fresh target data directory. Restore checks SQLite integrity, room references, and recoverability of each board before installing the database. It refuses to overwrite a database or to reuse a path with SQLite sidecars. Keep the original data directory, including its sidecars, until rooms have been verified on the replacement.

For this example, stage the backup at `/srv/e6paint/backup/rooms.db` in a private host directory readable by container UID 10001. The command restores to a fresh Docker volume.

```sh
docker volume create e6paint-recovered
docker run --rm \
  --mount type=volume,source=e6paint-recovered,target=/var/lib/e6paint \
  --mount type=bind,source=/srv/e6paint/backup,target=/backup,readonly \
  registry.example.com/e6paint-relay:1.0.0 restore /backup/rooms.db
```

Start the replacement relay with the recovered volume and verify a board using its original share link. Stop the old relay before diverting public traffic to the replacement. For ECS, keep the deployment's `.e6paint-volume` marker on the replacement mount. For Helm, run the restore command in a one-off pod on a fresh claim, remove that pod, and use that claim for the relay.

The [deployment workflow](../.github/workflows/deployment.yml) validates the Terraform modules with mocked plans, lints the chart, and checks Ansible syntax. Its image smoke test joins a room over WebSocket, restarts the original relay, and then joins the same room on a separate relay restored from a live backup.
