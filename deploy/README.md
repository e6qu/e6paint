# Deploy e6paint

[Server downloads](../docs/releases.md#run-the-server) · [Release images](../docs/releases.md#containers) · [System architecture](../DESIGN.md#4-system-architecture) · [Multiplayer netcode](../DESIGN.md#9-collaboration) · [Security](../SECURITY.md)

| Target | Web editor | Multiplayer relay |
| --- | --- | --- |
| [Single binary](#single-binary-server) | Embedded editor with CLI, HTTP and MCP | Same process, with bundled SQLite |
| [AWS ECS](#aws-ecs) | Fargate behind an HTTPS load balancer | Optional single ECS task on a designated EC2 instance with a retained EBS volume, or an external relay |
| [Google Cloud Run](#google-cloud-run) | Cloud Run v2 service | External HTTPS relay |
| [Azure Container Apps](#azure-container-apps) | Container App with external HTTPS ingress | External HTTPS relay |
| [Kubernetes](#kubernetes-with-helm) | Helm Deployment with optional Ingress | One pod on local or block storage, or an external relay |
| [Linux VM](#linux-vm-with-ansible) | Caddy with automatic HTTPS | One Podman container on the VM's persistent filesystem |

## Single-binary server

The [server download](../docs/releases.md#run-the-server) embeds the production
web build and the relay. The process binds to `127.0.0.1`. Serve one process for
each database on a writable, persistent local filesystem.

| Variable | Use |
| --- | --- |
| `E6PAINT_API_TOKEN` | Required secret for the board HTTP API, Streamable HTTP MCP, and browser attachment. Supply it through the service environment. |
| `E6PAINT_PORT` | Loopback HTTP port, default `7456`. |
| `E6PAINT_SERVER_DB` | SQLite path, default `./e6paint-server.db`. |
| `E6PAINT_PUBLIC_ORIGIN` | Exact public HTTPS origin when using Shauth. |

`e6paint-server serve` owns one automation board. Commands from the CLI,
`/api/v1/command`, and `/mcp` share that board. Changes to the document are
committed in SQLite before a successful command response. The website can
edit a browser-local board or join a stored collaboration room. To move a
board between the automation host and editor, use `e6paint-server cli
save-board FILE.e6p` or `e6paint-server cli open-board --replace FILE.e6p`
and the website's board file actions.

Use `e6paint-server backup NEW_FILE` for a consistent database snapshot while
the server runs. It includes rooms, account boards when configured, and the
automation board. Set `E6PAINT_SERVER_DB` to a new path in an existing
directory before running `e6paint-server restore BACKUP_FILE`. Browser-local
boards can be backed up as `.e6p` files from the editor.

From source, build the website first. Set the build directory when compiling
the server to embed it, or set it at runtime for an unbundled source build.

```sh
(cd crates/app && trunk build --release --public-url /)
E6PAINT_WEB_DIST="$PWD/crates/app/dist" cargo build --locked --release -p e6paint-server
```

### Automate a browser board

Start `e6paint-server serve --browser-board`. Open the site and the board or
room you want to automate. In that tab's developer console, attach it using
the server's own API token.

```js
const detach = await window.e6paint.attachHosted(prompt("E6Paint API token"));
```

The CLI, HTTP API, and MCP now run commands on the tab until it closes or
you invoke `detach()`. Only one tab can attach at a time. The tab uses its
normal browser, account, or room storage. Join a room before attaching if
you want collaborators in that room to see tool-driven edits.

### Public origin and Shauth

Set `E6PAINT_PUBLIC_ORIGIN` to the editor's exact external HTTPS origin. Put
the TLS proxy and [Shauth gateway](https://github.com/e6qu/shauth/blob/main/docs/gateway.md)
on the server's host. Use the same routing as the [public editor](#public-editor-with-shauth-accounts).
Send `/auth/*`, `/api/account/*`, `/rooms`, and `/ws/*` through the gateway.
Serve `/auth/signed-out` and the website assets directly from the server.
Keep the backend loopback-only and restrict access to the gateway and proxy
processes, which are trusted to set identity headers. Guests can edit and
save browser-local boards. Shauth provides account storage and room access.

For private administration, use the CLI and MCP locally or forward the
same loopback port over SSH. To expose the HTTP automation endpoints to
remote MCP clients, route `/api/v1/*` and `/mcp` over HTTPS with the external
Host preserved and the API bearer token passed through. WebSocket upgrade
forwarding on `/api/v1/browser` is required for browser attachment.

## Shauth CLI access

Register a native OAuth client with Shauth. Give it authorization-code,
refresh-token and device-authorization grants, a loopback redirect URI, and an
audience equal to the E6Paint HTTPS origin. Grant the resource scope
`e6paint.cli`. Inject the introspection credential only into the server.

| Setting | Purpose |
| --- | --- |
| `E6PAINT_PUBLIC_ORIGIN` | HTTPS origin and access-token audience |
| `E6PAINT_SHAUTH_ISSUER` | Exact issuer from Shauth discovery |
| `E6PAINT_SHAUTH_CLIENT_ID` | Registered native OAuth client identifier |
| `E6PAINT_SHAUTH_INTROSPECTION_URL` | Shauth OAuth introspection endpoint |
| `E6PAINT_SHAUTH_INTROSPECTION_USER` and `E6PAINT_SHAUTH_INTROSPECTION_PASSWORD` | Server-side introspection credentials |

The server checks the token's current Shauth session, issuer, audience,
scope, expiry, and client on each request. The account API edits the same saved
board as the signed-in browser editor. It commits changes using the board
revision and reports a conflict if another client saves a newer revision.

For a split web and relay deployment, run the `e6paint-server` image with
`serve --account-api`. Set `E6PAINT_ACCOUNT_RELAY_URL` to the relay's
loopback origin and place the account API in the relay and gateway's trusted
network namespace. The account API uses the relay's existing board storage.
Route `/api/v1/account/session` and `/api/v1/account/command` through the public
TLS proxy to this API. Continue routing browser traffic through its existing
cookie-based gateway. The API listens on `127.0.0.1:7456` by default. Set
`E6PAINT_ACCOUNT_API_ADDR` when the trusted proxy uses another interface.

[Configure an E6Paint CLI instance](../docs/releases.md#choose-a-cli-instance)

## Account MCP over OAuth

The stdio adapter uses the existing account command API after
`e6paint-mcp --public login`. For another server use a named profile with
the CLI's `oauth` or `shauth` table. The issuer must support OpenID Connect
discovery, same-origin endpoints, a native client with S256 PKCE, the
`e6paint.cli` scope and a token audience matching the server origin.
The issuer can have a tenant path. Device authorization is optional.

To use another identity provider, configure the same account settings above
with the `E6PAINT_OAUTH_` prefix in place of `E6PAINT_SHAUTH_`. Use one
issuer for the gateway and account API. Account keys are subjects within
that issuer. Migrate account identities before changing an existing issuer.
The provider must support RFC 7662 introspection with active status, issuer,
client ID, subject, expiry, scope and a single audience. Shauth identifies
access tokens with `token_use=access_token`. Generic providers may use
`token_type=Bearer` when `token_use` is absent.

For direct HTTP clients, register the public client `e6paint-mcp` with
authorization code and S256 PKCE. Register exact redirect URLs.
The public guide uses `http://127.0.0.1:17653/callback` for Pi,
`http://127.0.0.1:17653/callback/8mRwdURdYUX9` for Codex on the public URL,
`http://localhost:17654/callback` for Claude Code and
`http://127.0.0.1:17655/callback` for OpenCode. Other server URLs can
change the Codex callback path. Use the callback reported by the client.

Set `E6PAINT_MCP_OAUTH_CLIENT_ID=e6paint-mcp`. For Shauth, inject
`E6PAINT_MCP_INTROSPECTION_PASSWORD` separately from the CLI secret.
Generic providers can use the configured resource server credentials for
both endpoints or a dedicated MCP password with the MCP client ID.
Expose the following paths through the HTTPS reverse proxy to the account API.

* `POST /api/v1/account/mcp` runs the same MCP protocol against the signed-in
  account. The issuer must issue access tokens for the full endpoint URL
  as the audience with scope `e6paint.mcp`.
* `GET /.well-known/oauth-protected-resource/api/v1/account/mcp` publishes
  the resource URL, issuer and scope for OAuth discovery.

These routes are disabled until a client is configured. The account endpoint
requires native clients without an Origin header. It rejects CLI tokens
and local API tokens. Do not proxy the private automation endpoint as an
account endpoint. See the [MCP authorization specification](https://modelcontextprotocol.io/specification/latest/basic/authorization).

## Relay topology and storage

```mermaid
flowchart TB
    accTitle: Web editor and multiplayer relay deployment
    accDescr: Browsers load the static editor and connect to a room endpoint that routes all room traffic to one active relay on persistent storage.
    Browser["Browser tabs"] -->|HTML and assets| Web["Web editor replicas"]
    Browser -->|Room requests and WebSockets| Endpoint["TLS endpoint"]
    Endpoint --> Relay["One active relay"]
    Relay --> Data[("SQLite on persistent local storage")]
```

- Use one active relay per database and route all clients of each room to it.
  Web editor replicas serve static assets and can scale independently. A
  proxy can serve room traffic on the editor's origin or a dedicated origin.
  [Edit queues and commit order](../DESIGN.md#edit-queues-and-commit-order)
- Mount a persistent local filesystem, such as a filesystem on an attached
  block device. Keep the database and SQLite sidecars on the volume. Shared
  network filesystems and container writable layers are unsuitable for relay
  storage. [SQLite WAL](https://www.sqlite.org/wal.html)
- Use a separate relay for Cloud Run and Azure Container Apps. Cloud Run's
  writable layer is disposable, and Azure Files uses network storage. The ECS
  relay uses a host-mounted EBS volume because ECS-managed service task
  volumes are deleted with the task.
  [Cloud Run storage](https://docs.cloud.google.com/run/docs/overview/what-is-cloud-run) ·
  [Azure storage mounts](https://learn.microsoft.com/en-us/azure/container-apps/storage-mounts) ·
  [ECS EBS lifecycle](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/ebs-volumes.html)

| Setting | Default and use |
| --- | --- |
| `E6PAINT_PUBLIC_RELAY_URL` | Set the web image to a public HTTPS relay origin or `self` when the editor origin routes `/rooms` and `/ws/*`. |
| `E6PAINT_RELAY_UPSTREAM` | Set this on the web image when Caddy proxies `self` room traffic to an internal HTTP relay. |
| `PORT` | Web image port, normally `8080`. Cloud Run supplies this variable. |
| `E6PAINT_RELAY_ADDR` | `127.0.0.1:8480` for the native binary, `0.0.0.0:8480` in the image. |
| `E6PAINT_RELAY_DB` | `./e6paint-relay.db` for the native binary. The image entrypoint uses `/var/lib/e6paint/relay.db`. |
| `E6PAINT_MONITORING_ADDR` | Optional second listener for `GET /monitoring/observation`. Bind it on the internal network and route that path over HTTPS. |
| `E6PAINT_MONITORING_TOKEN` | Required with the monitoring listener. Supply a separate bearer credential of at least 32 characters through runtime secrets. |
| `E6PAINT_COMPACT_EVERY` | `500` committed batches per room checkpoint threshold. |

The relay image runs as UID and GID 10001. Give that account write access to
the mounted `/var/lib/e6paint` filesystem. Point clients to a trusted TLS
endpoint. For a manually configured web editor, use `?relay=https://…`.

## Public editor with Shauth accounts

To serve a public editor with optional sign-in, set `E6PAINT_PUBLIC_RELAY_URL`
to `self` and set `E6PAINT_SHAUTH_GATEWAY` to the internal HTTP origin of the
first-party Shauth relying-party gateway. The web image sends `/auth/*`,
`/api/account/*`, `/rooms`, and `/ws/*` through the gateway. The signed-out URL
`/auth/signed-out` serves the editor so people can keep working locally.

Set `E6PAINT_PUBLIC_ORIGIN` on the relay to the editor's exact public HTTPS
origin. The relay must bind to loopback in the gateway's network namespace,
and the gateway's upstream must point at that listener. This keeps the relay
inaccessible to other containers that could otherwise supply identity headers.
Keep the relay's SQLite volume and the gateway's PostgreSQL session database
on persistent storage. The gateway must close proxied WebSockets when their
sessions end. [Shauth gateway configuration](https://github.com/e6qu/shauth/blob/main/docs/gateway.md)

Use the gateway's `/auth/login` as the Shauth catalog launch URL. The public
editor itself opens at `/`. Serve `/me` and `/me/*` from the web image or
packaged server. The profile page reads identity from `/auth/session` and
the saved revision from `/api/account/board`. Signed-in users can save one
board per account, download it as an `.e6p` file, and use room invitations. The account snapshot
shares the relay database and is covered by its backup and restore commands.

The monitoring listener serves the `e6qu.monitoring/v2` observation contract.
It checks the live SQLite database and reports aggregate stored-room and
account-board counts. Register its HTTPS URL and its bearer credential with
Shauth. The listener serves only observations.

## Build the images

The deployment workflow publishes `e6paint-web`, `e6paint-relay`, and `e6paint-server` to
GitHub Container Registry with 12-character commit tags from `main` and
version tags from GitHub releases. Each manifest includes `linux/amd64`
and `linux/arm64`. Both images pass a smoke test on native runners
before publication. See the [release tag convention](../docs/releases.md#containers).

For a local build, build the web distribution and a Linux relay binary on a Linux host or runner matching the target architecture. Use Linux AMD64 for the cloud examples.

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

- The build script defaults to Docker Buildx. For Podman with named build
  contexts, set `E6PAINT_CONTAINER_ENGINE=podman`. To supply existing artifacts,
  pass `WEB_DIST LINUX_RELAY_BINARY` after the image names.
- Use a digest for immutable image references. For Terraform, call the
  module from a root configuration with the provider configured, then run
  `terraform init` and `terraform plan` in that root.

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

### Take a backup

- Run `e6-relay backup NEW_FILE` while the relay serves rooms or after it
  stops. SQLite captures committed edits, including commits still in the WAL.
  [SQLite live snapshots](https://www.sqlite.org/lang_vacuum.html#vacuuminto)
- Take a backup before upgrades. Use a fresh filename and copy the backup to
  separate private storage. It contains board data and room credentials.
- On Kubernetes, run the command via `kubectl exec` in the relay container
  and export the file from the PVC. With a native binary, set
  `E6PAINT_RELAY_DB` to the source database.

On the Ansible VM, this command uses the default data root.

```sh
sudo podman exec e6paint-relay e6-relay backup /var/lib/e6paint/rooms-2026-12-20.db
```

The VM host file is `/var/lib/e6paint/rooms/rooms-2026-12-20.db`.

### Recover a room database

1. Prepare a fresh target directory or volume. Keep the original database and
   its sidecars available for recovery.
2. Run `e6-relay restore BACKUP_FILE` against the fresh target. Restore
   verifies SQLite integrity, room references, and board replay before
   publishing the database. An existing database or sidecar blocks restore.
3. Start the replacement relay and join a board using its original share link
   before routing public room traffic to it.

For a planned migration, stop the old relay before taking the final backup.
Edits committed after an earlier live backup are outside that snapshot.

For Docker, put `rooms.db` in `/srv/e6paint/backup` and give container UID
10001 read access to that private backup directory.

```sh
docker volume create e6paint-recovered
docker run --rm \
  --mount type=volume,source=e6paint-recovered,target=/var/lib/e6paint \
  --mount type=bind,source=/srv/e6paint/backup,target=/backup,readonly \
  registry.example.com/e6paint-relay:1.0.0 restore /backup/rooms.db
```

- **ECS.** Create the `.e6paint-volume` marker on the replacement mount.
- **Helm.** Restore in a one-off pod on a fresh claim, remove that pod, and
  select the claim for the relay.

The image smoke test checks the original share link after a relay restart and
again on a separate relay recovered from a live backup. [Deployment checks](../.github/workflows/deployment.yml)

### Guest MCP boards

Guest storage is opt-in. Set `E6PAINT_GUEST_DB` to a separate durable SQLite
file writable by the server process. When serving the web image separately,
set `E6PAINT_GUEST_ENABLED=true` on that image. Route only `/api/v1/guest` and
its children to the same API server under HTTPS. Disable access logging on
these routes. The UUID in each private URL grants full access to one board.
Keep the account OAuth routes and their authentication unchanged.

The browser creates a board with a JSON POST to `/api/v1/guest` and receives
its UUID. The board endpoint supports GET, revision-checked PUT with
`E6Paint-Board-Revision`, and permanent DELETE. The MCP client posts to the
board endpoint's `/mcp` child. The editor generates both links. Guest sessions
release their active slot after 900 seconds without a request. HTTP 429 means
the active or saved capacity has been reached. There is no automatic eviction.

## Site administration

On an account-enabled installation, open **My account → Administration**.
The gateway must strip incoming identity headers and set
`X-Forwarded-Subject`, `X-Forwarded-User` and `X-Forwarded-Role` from its
own session. Only a single role of `admin` grants this view. Room invitations
grant no site privileges. Keep the relay on its private loopback listener.

- Users include saved-board owners and accounts seen by e6paint since
  activity collection began. The list excludes accounts that have never
  used e6paint and local-only boards.
- Account and guest activity expires after 15 minutes. A user interaction
  marks the next account check as active. Idle session polls do not extend
  presence. Accessing a saved account board marks that workspace active.
  Shared rooms report their current participant count.
- The guest service reports anonymous labels, last activity and revisions
  every 30 seconds. In split deployments it uses the private loopback
  `PUT /internal/guest-activity` endpoint. Never forward that path from the
  public proxy. The page reports guest activity unavailable after 90 seconds
  without an update. Guest links and snapshots stay in the guest service.
- Deploy matching web, relay and account API versions. Static Pages has
  no site administration or server-side user directory.
