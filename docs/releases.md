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
The commands below use `v1.2.3` as an example. Substitute the version and
architecture you downloaded. For the server, CLI or MCP, use the matching archive
prefix and executable shown above.

## macOS

In Terminal, change to the directory containing the archive and `SHA256SUMS`.
Compare the command output with the matching line in `SHA256SUMS` before
extracting.

```sh
shasum -a 256 e6paint-desktop-v1.2.3-macos-arm64.tar.gz
mkdir e6paint-desktop-v1.2.3
tar -xzf e6paint-desktop-v1.2.3-macos-arm64.tar.gz -C e6paint-desktop-v1.2.3
cd e6paint-desktop-v1.2.3
./e6paint-desktop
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
Get-FileHash .\e6paint-desktop-v1.2.3-windows-amd64.zip -Algorithm SHA256
Expand-Archive .\e6paint-desktop-v1.2.3-windows-amd64.zip .\e6paint-desktop-v1.2.3
Set-Location .\e6paint-desktop-v1.2.3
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
sha256sum e6paint-desktop-v1.2.3-linux-amd64.tar.gz
mkdir e6paint-desktop-v1.2.3
tar -xzf e6paint-desktop-v1.2.3-linux-amd64.tar.gz -C e6paint-desktop-v1.2.3
cd e6paint-desktop-v1.2.3
./e6paint-desktop
```

## Check the build

Run an executable with `--version` for its version or `--release-info` for
JSON with its name, version, OS, CPU architecture, Git revision, Git tag, and
release URL. Builds without a release tag report `null` for the tag and URL.
Unstamped source builds also report `null` for the revision.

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

### Connect an agent

Extract the `e6paint-mcp` archive. From the extracted directory, set the
absolute path and check that the binary launches.

```sh
server="$PWD/e6paint-mcp"
"$server" --version
```

In Windows PowerShell, use the `.exe` path.

```powershell
$server = (Resolve-Path .\e6paint-mcp.exe).Path
& $server --version
```

Run the pair of commands for your client in the same shell.

| Client | Register the server | Check the registration |
| --- | --- | --- |
| [Codex](https://developers.openai.com/codex/mcp) | `codex mcp add e6paint -- "$server"` | `codex mcp get e6paint` |
| [Claude Code](https://code.claude.com/docs/en/mcp) | `claude mcp add --scope user --transport stdio e6paint -- "$server"` | `claude mcp list` |
| [OpenCode 2](https://opencode.ai/docs/mcp-servers/#local) | `opencode mcp add --global e6paint -- "$server"` | `opencode debug config` shows `e6paint` under `mcp.servers` |
| [Pi](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/mcp.md) | `pi mcp add e6paint -- "$server"` | `pi mcp list` |

Open a new agent session and ask it to call `board_read` on E6Paint. The
client starts a private board over standard input and output. For a saved
board or edits shared with the desktop, browser, or CLI, see the
[MCP guide and agent skill](../MCP.md#protocol-and-documentation).

## Containers

Both images use Linux `amd64` and `arm64` manifests. Use the plain version
tag to let the container runtime pick the platform, or append the architecture
to select a single image.

| Component | Multiarch | AMD64 | ARM64 |
| --- | --- | --- | --- |
| Web | `ghcr.io/e6qu/e6paint-web:v1.2.3` | `ghcr.io/e6qu/e6paint-web:v1.2.3-amd64` | `ghcr.io/e6qu/e6paint-web:v1.2.3-arm64` |
| Relay | `ghcr.io/e6qu/e6paint-relay:v1.2.3` | `ghcr.io/e6qu/e6paint-relay:v1.2.3-amd64` | `ghcr.io/e6qu/e6paint-relay:v1.2.3-arm64` |

The [deployment guide](../deploy/README.md) covers
volumes, environment variables, and how the images work together.

[Quickstart](quickstart.md) · [All guides](../README.md#pick-a-guide)
