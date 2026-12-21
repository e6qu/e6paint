# Install E6Paint

Download a native archive and `SHA256SUMS` from the same
[GitHub release](https://github.com/e6qu/e6paint/releases/latest). Choose the
archive for the executable you want. Each tool can be downloaded on its own.

| What you want | Archive prefix | Executable |
| --- | --- | --- |
| Desktop editor | `e6paint-v` | `e6paint` |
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
architecture you downloaded. For the CLI or MCP, use the matching archive
prefix and executable shown above.

## macOS

In Terminal, change to the directory containing the archive and `SHA256SUMS`.
Compare the command output with the matching line in `SHA256SUMS` before
extracting.

```sh
shasum -a 256 e6paint-v1.2.3-macos-arm64.tar.gz
mkdir e6paint-v1.2.3
tar -xzf e6paint-v1.2.3-macos-arm64.tar.gz -C e6paint-v1.2.3
cd e6paint-v1.2.3
./e6paint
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
Get-FileHash .\e6paint-v1.2.3-windows-amd64.zip -Algorithm SHA256
Expand-Archive .\e6paint-v1.2.3-windows-amd64.zip .\e6paint-v1.2.3
Set-Location .\e6paint-v1.2.3
.\e6paint.exe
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
needs a graphical session. Compare the first command's output with the matching
line in `SHA256SUMS` before extracting.

```sh
sha256sum e6paint-v1.2.3-linux-amd64.tar.gz
mkdir e6paint-v1.2.3
tar -xzf e6paint-v1.2.3-linux-amd64.tar.gz -C e6paint-v1.2.3
cd e6paint-v1.2.3
./e6paint
```

## CLI and MCP

- Run `./e6paint-cli --help` or `.\e6paint-cli.exe --help` to see CLI commands.
  Run `e6paint-cli serve` to start a local headless board or `e6paint --api`
  to open the editor with its local HTTP interface. Follow the
  [CLI walkthrough](https://github.com/e6qu/e6paint#cli) for token setup and
  example commands.
- For a private MCP board, give the client the absolute path to
  `e6paint-mcp` and leave the argument list empty. Run `e6paint-mcp --version`
  once to verify the executable launches and handle any first-run prompt.
  For Codex, run one of these commands from the extracted directory.

  ```sh
  codex mcp add e6paint -- "$PWD/e6paint-mcp"
  ```

  ```powershell
  codex mcp add e6paint -- (Resolve-Path .\e6paint-mcp.exe).Path
  ```

  Add `--connect` when you want the MCP process to use an existing local
  board host. See the [MCP guide](https://github.com/e6qu/e6paint/blob/main/MCP.md).

## Containers

Both images use Linux `amd64` and `arm64` manifests. Use the plain version
tag to let the container runtime pick the platform, or append the architecture
to select a single image.

| Component | Multiarch | AMD64 | ARM64 |
| --- | --- | --- | --- |
| Web | `ghcr.io/e6qu/e6paint-web:v1.2.3` | `ghcr.io/e6qu/e6paint-web:v1.2.3-amd64` | `ghcr.io/e6qu/e6paint-web:v1.2.3-arm64` |
| Relay | `ghcr.io/e6qu/e6paint-relay:v1.2.3` | `ghcr.io/e6qu/e6paint-relay:v1.2.3-amd64` | `ghcr.io/e6qu/e6paint-relay:v1.2.3-arm64` |

The [deployment guide](https://github.com/e6qu/e6paint/tree/main/deploy) covers
volumes, environment variables, and how the images work together.
