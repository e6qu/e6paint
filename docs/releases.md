# Install E6Paint

Choose an archive from the [latest GitHub release](https://github.com/e6qu/e6paint/releases/latest).
Verify it against the release's SHA-256 checksums before extracting. You can
copy the matching checksum from the release notes or download `SHA256SUMS`.

| What you want | Archive prefix | Executable |
| --- | --- | --- |
| Desktop editor | `e6paint-desktop-v` | `e6paint-desktop` |
| Self-hosted website, SQLite, CLI, HTTP and MCP | `e6paint-server-v` | `e6paint-server` |
| CLI and headless API host | `e6paint-cli-v` | `e6paint-cli` |
| MCP over standard input and output | `e6paint-mcp-v` | `e6paint-mcp` |

On Windows each executable has an `.exe` extension.

| Your system | Archive suffix |
| --- | --- |
| Mac with Apple silicon | `macos-arm64.tar.gz` |
| Mac with an Intel processor | `macos-amd64.tar.gz` |
| Windows 11 on Arm | `windows-arm64.zip` |
| Windows on a 64-bit Intel or AMD processor | `windows-amd64.zip` |
| Linux on AArch64 | `linux-arm64.tar.gz` |
| Linux on x86-64 | `linux-amd64.tar.gz` |

On macOS, check **Apple menu → About This Mac**. On Windows, check
**Settings → System → About → System type**. On Linux, run `uname -m`.
For MCP, go directly to [Connect an agent](#connect-an-agent). The desktop
commands below expect exactly one matching desktop archive in the current
folder alongside the downloaded checksum file.

## Board sync safety in v1.3.1

Avoid syncing with v1.3.0. Independent boards can reuse element IDs and lose content during merge. Update both sides before syncing. Start with a fresh empty destination. Once paired, both copies can create shapes offline and sync them later.

## Highlights in v1.3.0

- **Local server and MCP** — extract the `services` folder alongside the desktop executable. From **Servers and MCP**, start the bundled server or enable the canvas listener and register it with a detected Claude Code, Codex, OpenCode 2 or Pi installation.
- **Updates** — published desktop builds and interactive CLI sessions check GitHub for a stable platform release, caching successful checks for a day. Set `E6PAINT_NO_UPDATE_CHECK=1` to skip automatic checks. Use **Update desktop** or `e6paint-cli update` to install. Stop the local server before updating and restart the desktop afterwards.
- **Animated GIF** — choose a scene, trim the time range, set pixel width and frame interval, and export a looping or single-play animation.
- **Desktop connections** — use the share icon to open Servers and MCP. Check local activity, sign in to a server and sync a board on demand.
- **Vector editing** — merge and split contours, edit Bézier handles, erase with a brush and move rotation pivots.
- **Workspace** — switch canvas tabs, replay commands from the Actions log and record editable scene macros.
- **Shaders** — browse source across scenes, jump to definitions and edit the [Mandelbrot demo](https://e6qu.github.io/e6paint/#demo/mandelbrot/iris/slide/1) in WGSL.
- **Presentations** — explore [Planets](https://e6qu.github.io/e6paint/#demo/planets/iris/slide/1) with mapped globes, moving weather and updated fuel budgets. Audience windows adapt to slow frames.
- **MCP** — connect to a saved board through Shauth or create a private link in [guest mode](https://paint.dev.e6qu.dev/#guest). Hosted connections need no local e6paint installation.

**Script migration** — replace the old scene shortcut `mandelbrot()` with `command({"op":"create_mandelbrot"})`. Custom shaders that called the old intrinsic need their own [WGSL function](https://github.com/e6qu/e6paint/blob/v1.3.0/crates/editor/src/animation/mandelbrot.wgsl).

## macOS

In Terminal, change to the directory containing the archive and `SHA256SUMS`.
Compare the command output with the matching line in `SHA256SUMS` before
extracting.

```sh
(
  set -e
  set -- e6paint-desktop-v*-macos-*.tar.gz
  test "$#" -eq 1 && test -f "$1" || exit 1
  awk -v file="$1" '$2 == file { print }' SHA256SUMS | shasum -a 256 -c -
  mkdir e6paint-desktop-app
  tar -xzf "$1" -C e6paint-desktop-app
  cd e6paint-desktop-app
  ./e6paint-desktop
)
```

The executable has no Developer ID signature or Apple notarization. If
Gatekeeper blocks the first launch, confirm the official download and checksum.
Then open **System Settings → Privacy & Security**, select **Open Anyway**
for E6Paint, and confirm the prompt. After approval, launch it again if the
window has not opened. Managed Macs may hide the exception. If macOS reports
malware or a damaged file, stop and check the download with your administrator.
[Apple's Gatekeeper instructions](https://support.apple.com/en-us/102445)

## Windows

In PowerShell, change to the directory containing the archive and `SHA256SUMS`.
Compare the reported hash with the matching line in `SHA256SUMS`
(case is irrelevant).

```powershell
$archive = @(Get-ChildItem -File e6paint-desktop-v*-windows-*.zip)
if ($archive.Count -ne 1) { throw "Choose one desktop archive" }
$expected = (Get-Content SHA256SUMS | Where-Object { ($_ -split '\s+')[1] -eq $archive[0].Name })
if (!$expected -or (Get-FileHash $archive[0].FullName).Hash -ne ($expected -split '\s+')[0]) { throw "Checksum mismatch" }
Expand-Archive $archive[0].FullName .\e6paint-desktop-app -ErrorAction Stop
Set-Location .\e6paint-desktop-app
.\e6paint-desktop.exe
```

The executable has no Windows publisher signature. If Microsoft Defender
SmartScreen displays an unrecognized-app prompt, confirm the official download
and checksum. Select **More info → Run anyway** if Windows offers that
file-specific choice. If Windows blocks the downloaded file at the attachment
level, right-click the verified executable, choose **Properties → General →
Unblock**, and apply the change if the checkbox is present. If Smart App Control
or an organization policy blocks the executable, ask your administrator.
[Microsoft's guidance on blocked downloads](https://support.microsoft.com/en-us/windows/security/information-about-the-attachment-manager-in-microsoft-windows)

## Linux

The archive targets Ubuntu 24.04's GNU C library baseline. The desktop editor
needs a graphical session and uses XDG Desktop Portal or Zenity for file
dialogs. On a minimal Ubuntu X11 installation, install `libxkbcommon-x11-0`.
Compare the first command's output with the matching
line in `SHA256SUMS` before extracting.

```sh
(
  set -e
  set -- e6paint-desktop-v*-linux-*.tar.gz
  test "$#" -eq 1 && test -f "$1" || exit 1
  awk -v file="$1" '$2 == file { print }' SHA256SUMS | sha256sum -c -
  mkdir e6paint-desktop-app
  tar -xzf "$1" -C e6paint-desktop-app
  cd e6paint-desktop-app
  ./e6paint-desktop
)
```

## Check the build

Run an executable with `--version` for its version or `--release-info` for
JSON with its name, version, OS, CPU architecture, Git revision, Git tag, and
release URL. Builds without a release tag report `null` for the tag and URL.
Unstamped source builds also report `null` for the revision.

## Update an installed executable

Run `e6paint-desktop update`, `e6paint-server update`, `e6paint-cli update`,
or `e6paint-mcp update` to install the latest stable E6Paint release of that
executable. Append `--check` to see whether a newer release is available
without modifying the installation. On Windows, use the corresponding
`.exe` command.

The updater selects the archive for your operating system and CPU, verifies
its SHA-256 digest from GitHub Releases, and replaces the executable in place.
It requires write access to the installation directory. Restart a running
desktop, server, or MCP process to use the new version. Use the deployment's
normal image update procedure for containers.

## Run the server

Extract the `e6paint-server` archive for your platform. It embeds the website
and SQLite and runs without a graphical session, a separate web bundle, or
a database service. It serves the editor at `http://127.0.0.1:7456/`, the
board API at `/api/v1/command`, and Streamable HTTP MCP at `/mcp`.

On macOS or Linux, start the server and read its persistent automation board
from the same shell.

```sh
export E6PAINT_API_TOKEN="$(openssl rand -hex 32)"
export E6PAINT_SERVER_DB="$PWD/e6paint-server.db"
./e6paint-server serve &
server_pid=$!
# Wait for the listening message before using the CLI.
./e6paint-server cli read
kill "$server_pid"
```

On Windows, start it from PowerShell. Use another terminal with the same
token and port for `e6paint-server.exe cli read`. Stop the server with Ctrl+C.

```powershell
$bytes = New-Object byte[] 32
$rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
$env:E6PAINT_API_TOKEN = [BitConverter]::ToString($bytes).Replace('-', '')
$env:E6PAINT_SERVER_DB = Join-Path (Get-Location) e6paint-server.db
.\e6paint-server.exe serve
```

The download includes the CLI and MCP adapters as subcommands. The separate
`e6paint-cli` and `e6paint-mcp` executables also work with the same server.
See [deployment, storage, and browser attachment](../deploy/README.md#single-binary-server)
and [shared MCP clients](../MCP.md#shared-board).

## CLI and MCP

Run `./e6paint-cli --help` or `.\e6paint-cli.exe --help` to list commands.
Use `e6paint-cli serve` for a headless board or `e6paint-desktop --api` for the
desktop editor with its local HTTP interface. [CLI walkthrough](../README.md#cli)

### Choose a CLI instance

Run `e6paint-cli config init` to create the file and `e6paint-cli config path`
to locate it. Use the same commands with `e6paint-cli.exe` on Windows.

| Operating system | Default configuration file |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/e6paint/config.toml`, or `~/.config/e6paint/config.toml` |
| macOS | `~/Library/Application Support/e6paint/config.toml` |
| Windows | `%APPDATA%\e6paint\config.toml` |

Configure the local editor and the public E6Paint server in one file. The
public server uses Shauth, our single sign-on service.

```toml
default_instance = "desktop"

[instances.desktop]
kind = "desktop"
url = "http://127.0.0.1:7456"

[instances.public]
kind = "server"
url = "https://paint.dev.e6qu.dev"

[instances.public.shauth]
issuer = "https://auth.dev.e6qu.dev"
client_id = "e6paint-cli"
callback_port = 17652
```

Open the desktop with `e6paint-desktop --api`, then run `e6paint-cli read`.
The default profile is used unless you select another one for a command.

```sh
e6paint-cli --instance public login
e6paint-cli --instance public read
```

For browser login, open the printed Shauth URL on the computer running the
CLI. It uses an authorization code with S256 PKCE and a callback bound to
IPv4 loopback. On a headless machine use
`e6paint-cli --instance public login --device-code`, then open the displayed
verification page and enter the code. Both flows use the same signed-in
account and saved board. Saving an account board can return a conflict if
another editor or CLI changed it first. Read its current state before
retrying changes.

A profile without Shauth uses the desktop or server's local API bearer,
supplied by `E6PAINT_API_TOKEN` when needed. The configuration file contains
instance coordinates only. Shauth access and refresh tokens are stored
separately in the operating system's per-user local application data.
`E6PAINT_CONFIG_FILE` and `E6PAINT_CREDENTIALS_DIR` can set absolute paths for
isolated installations. See [server setup](../deploy/README.md#shauth-cli-access)
for registering another E6Paint server.

### Connect an agent

#### Guest board without sign-in

Open [Guest mode](https://paint.dev.e6qu.dev/#guest) and select **Create guest board**.
Open **Guest** on the canvas. Use **Copy MCP URL** with a Streamable HTTP client
without OAuth, or run the command from **Copy Codex command**. Ask your agent
to call `board_read`. Reload the editor to see changes made by the agent.
Use **Copy board link** to return on another device.

Keep both links private. Anyone with either link can change or delete the board.
After 15 minutes without a request the board releases its active slot. Reopen
the link to resume. Ten boards can be active and 100 can be saved. If all
100 are saved, a guest must explicitly delete a board to make space.

[GitHub Pages guests](https://e6qu.github.io/e6paint/#guest) stay in the current
browser's IndexedDB. Export a file before switching browsers or clearing site
data. Pages has no remote guest MCP server.

#### Saved account board with OAuth

Use your existing MCP client with the saved board on [E6Paint](https://paint.dev.e6qu.dev).
No local E6Paint installation, adapter, API key or client secret is needed.

1. Choose one setup below. The client provides a sign-in link.
2. Open that link on the same computer, sign in with Shauth and approve
   access to read and change your saved board. Never paste tokens into chat.
3. Return to your agent and ask it to call `board_read` on `e6paint-cloud`.
   In the editor, use **Account → Download saved board**, then **Open board**
   to load the result. Save local edits first. The live canvas stays separate.

If discovery returns 404, the host has not enabled account MCP. Installing
a local executable will not enable the hosted endpoint.

#### Server URL

Choose Streamable HTTP and OAuth in your client. If asked, use client ID e6paint-mcp and scope e6paint.mcp.

```text
https://paint.dev.e6qu.dev/api/v1/account/mcp
```

#### Codex

Paste into your terminal. Codex prints the authorization link. To sign in again, run `codex -c mcp_oauth_callback_port=17653 mcp login e6paint-cloud`.

```sh
codex -c mcp_oauth_callback_port=17653 mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp
```

#### Claude Code

Paste into your terminal. In Claude Code, open /mcp, select e6paint-cloud and choose Authenticate.

```sh
claude mcp add --scope user --transport http --client-id e6paint-mcp --callback-port 17654 e6paint-cloud https://paint.dev.e6qu.dev/api/v1/account/mcp
```

#### Pi

Paste both lines into your terminal. Pi prints the authorization link.

```sh
pi mcp add e6paint-cloud --url https://paint.dev.e6qu.dev/api/v1/account/mcp --oauth-client-id e6paint-mcp --oauth-callback-port 17653
pi mcp login e6paint-cloud
```

#### OpenCode 2

Create opencode.jsonc with this block or merge the server entry into your existing config. Then run `opencode mcp auth --standalone e6paint-cloud`.

```json
{"mcp":{"servers":{"e6paint-cloud":{"type":"remote","url":"https://paint.dev.e6qu.dev/api/v1/account/mcp","oauth":{"client_id":"e6paint-mcp","scope":"e6paint.mcp","redirect_uri":"http://127.0.0.1:17655/callback"}}}}}
```
