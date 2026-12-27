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

Download **e6paint-mcp** for your system and extract it to a permanent
folder. Open a terminal in that folder with your agent installed. Paste
one block for your client. The shell resolves the full executable path,
including spaces. Start a fresh session and ask it to call `board_read`.

#### Private board

This board lasts for one agent process. These commands also work with v1.2.1.

#### macOS and Linux

**Codex**

```sh
./e6paint-mcp --version &&
codex mcp add e6paint -- "$(pwd -P)/e6paint-mcp" &&
codex mcp get e6paint
```

**Claude Code**

```sh
./e6paint-mcp --version &&
claude mcp add --scope user --transport stdio e6paint -- "$(pwd -P)/e6paint-mcp" &&
claude mcp list
```

**Pi**

```sh
./e6paint-mcp --version &&
pi mcp add e6paint -- "$(pwd -P)/e6paint-mcp" &&
pi mcp list
```

**OpenCode 2**

```sh
./e6paint-mcp --version &&
opencode mcp add --global e6paint -- "$(pwd -P)/e6paint-mcp" &&
opencode debug config --standalone | grep e6paint
```

#### PowerShell 7 or later

**Codex**

```powershell
.\e6paint-mcp.exe --version &&
codex mcp add e6paint -- (Resolve-Path .\e6paint-mcp.exe).Path &&
codex mcp get e6paint
```

**Claude Code**

```powershell
.\e6paint-mcp.exe --version &&
claude mcp add --scope user --transport stdio e6paint -- (Resolve-Path .\e6paint-mcp.exe).Path &&
claude mcp list
```

**Pi**

```powershell
.\e6paint-mcp.exe --version &&
pi mcp add e6paint -- (Resolve-Path .\e6paint-mcp.exe).Path &&
pi mcp list
```

**OpenCode 2**

```powershell
.\e6paint-mcp.exe --version &&
opencode mcp add --global e6paint -- (Resolve-Path .\e6paint-mcp.exe).Path &&
opencode debug config --standalone | Select-String e6paint
```

### Connect to a saved online board

Use an MCP build whose `--help` lists `--public`. The client opens the saved
board at [paint.dev.e6qu.dev](https://paint.dev.e6qu.dev). Paste one block,
open the printed URL in a browser and approve access. The registration
uses the name `e6paint-cloud` so it can coexist with a private board.
Start a new session and ask for `board_read` on `e6paint-cloud`. Changes
are saved to your account. Reload the saved board in the browser to see them.

#### macOS and Linux

**Codex**

```sh
./e6paint-mcp --version &&
./e6paint-mcp --public login &&
codex mcp add e6paint-cloud -- "$(pwd -P)/e6paint-mcp" --public &&
codex mcp get e6paint-cloud
```

**Claude Code**

```sh
./e6paint-mcp --version &&
./e6paint-mcp --public login &&
claude mcp add --scope user --transport stdio e6paint-cloud -- "$(pwd -P)/e6paint-mcp" --public &&
claude mcp list
```

**Pi**

```sh
./e6paint-mcp --version &&
./e6paint-mcp --public login &&
pi mcp add e6paint-cloud -- "$(pwd -P)/e6paint-mcp" --public &&
pi mcp list
```

**OpenCode 2**

```sh
./e6paint-mcp --version &&
./e6paint-mcp --public login &&
opencode mcp add --global e6paint-cloud -- "$(pwd -P)/e6paint-mcp" --public &&
opencode debug config --standalone | grep e6paint-cloud
```

#### PowerShell 7 or later

**Codex**

```powershell
.\e6paint-mcp.exe --version &&
.\e6paint-mcp.exe --public login &&
codex mcp add e6paint-cloud -- (Resolve-Path .\e6paint-mcp.exe).Path --public &&
codex mcp get e6paint-cloud
```

**Claude Code**

```powershell
.\e6paint-mcp.exe --version &&
.\e6paint-mcp.exe --public login &&
claude mcp add --scope user --transport stdio e6paint-cloud -- (Resolve-Path .\e6paint-mcp.exe).Path --public &&
claude mcp list
```

**Pi**

```powershell
.\e6paint-mcp.exe --version &&
.\e6paint-mcp.exe --public login &&
pi mcp add e6paint-cloud -- (Resolve-Path .\e6paint-mcp.exe).Path --public &&
pi mcp list
```

**OpenCode 2**

```powershell
.\e6paint-mcp.exe --version &&
.\e6paint-mcp.exe --public login &&
opencode mcp add --global e6paint-cloud -- (Resolve-Path .\e6paint-mcp.exe).Path --public &&
opencode debug config --standalone | Select-String e6paint-cloud
```

#### Building the remote adapter before the next release

v1.2.1 supports private boards and local hosts. For online boards install
[Rust and the native build prerequisites](https://github.com/e6qu/e6paint/blob/main/CONTRIBUTING.md)
and use the current main branch. The following commands build the adapter
and register it without requiring the download above.

#### macOS and Linux

**Codex**

```sh
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
codex mcp add e6paint-cloud -- "$(command -v e6paint-mcp)" --public &&
codex mcp get e6paint-cloud
```

**Claude Code**

```sh
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
claude mcp add --scope user --transport stdio e6paint-cloud -- "$(command -v e6paint-mcp)" --public &&
claude mcp list
```

**Pi**

```sh
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
pi mcp add e6paint-cloud -- "$(command -v e6paint-mcp)" --public &&
pi mcp list
```

**OpenCode 2**

```sh
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
opencode mcp add --global e6paint-cloud -- "$(command -v e6paint-mcp)" --public &&
opencode debug config --standalone | grep e6paint-cloud
```

#### PowerShell 7 or later

**Codex**

```powershell
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
codex mcp add e6paint-cloud -- (Get-Command e6paint-mcp.exe).Source --public &&
codex mcp get e6paint-cloud
```

**Claude Code**

```powershell
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
claude mcp add --scope user --transport stdio e6paint-cloud -- (Get-Command e6paint-mcp.exe).Source --public &&
claude mcp list
```

**Pi**

```powershell
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
pi mcp add e6paint-cloud -- (Get-Command e6paint-mcp.exe).Source --public &&
pi mcp list
```

**OpenCode 2**

```powershell
cargo install --locked --git https://github.com/e6qu/e6paint --branch main --features native-tools --bin e6paint-mcp e6-app &&
e6paint-mcp --version &&
e6paint-mcp --public login &&
opencode mcp add --global e6paint-cloud -- (Get-Command e6paint-mcp.exe).Source --public &&
opencode debug config --standalone | Select-String e6paint-cloud
```

For a shared local host or other OAuth providers, see the
[MCP guide](https://github.com/e6qu/e6paint/blob/main/MCP.md).
