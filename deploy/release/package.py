"""Package and exercise each native E6Paint executable on its target platform."""

from contextlib import contextmanager
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile


PRODUCTS = ("e6paint-desktop", "e6paint-server", "e6paint-cli", "e6paint-mcp")


def smoke(binary: Path, product: str, version: str, platform: str) -> None:
    def run(*args, request=None):
        result = subprocess.run(
            [str(binary), *args],
            input=request,
            capture_output=True,
            encoding="utf-8",
            timeout=30,
            env={**os.environ, "E6PAINT_BOARD_DIR": str(binary.parent / "smoke-board")},
        )
        if result.returncode:
            raise RuntimeError(f"{binary.name} {args} failed: {result.stderr.strip()}")
        return result.stdout

    expected_version = f"{product} {version}"
    if run("--version").strip() != expected_version:
        raise RuntimeError(f"{product} did not report {expected_version}")
    if "update [--check]" not in run("update", "--help"):
        raise RuntimeError(f"{product} did not expose its update command")
    tag = os.environ.get("E6PAINT_RELEASE_TAG") or None
    expected_os, expected_arch = platform.split("-")
    expected_metadata = {
        "binary": product,
        "version": version,
        "revision": os.environ.get("E6PAINT_RELEASE_REVISION") or None,
        "tag": tag,
        "release_url": f"https://github.com/e6qu/e6paint/releases/tag/{tag}" if tag else None,
        "os": expected_os,
        "arch": {"amd64": "x86_64", "arm64": "aarch64"}[expected_arch],
    }
    if json.loads(run("--release-info")) != expected_metadata:
        raise RuntimeError(f"{product} returned unexpected build metadata")
    if product == "e6paint-server":
        smoke_server(binary)
    if product == "e6paint-cli":
        schema = json.loads(run("schema"))
        if schema["type"] != "object" or not schema["oneOf"]:
            raise RuntimeError("The packaged CLI returned an invalid board command schema")
    if product != "e6paint-mcp":
        return

    protocol = "2025-11-25"
    requests = [
        {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": protocol,
                "clientInfo": {"name": "release-smoke", "version": "1"},
                "capabilities": {},
            },
        },
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
    ]
    output = run(request="".join(json.dumps(message) + "\n" for message in requests))
    replies = {reply["id"]: reply for reply in map(json.loads, output.splitlines())}
    initialized = replies[1]["result"]
    if initialized["protocolVersion"] != protocol or initialized["serverInfo"] != {
        "name": "e6paint",
        "version": version,
    }:
        raise RuntimeError("The packaged MCP server returned unexpected release metadata")
    tools = replies[2]["result"]["tools"]
    if not any(tool["name"] == "board_command" for tool in tools):
        raise RuntimeError("The packaged MCP server did not expose board_command")


def smoke_server(binary: Path) -> None:
    directory = binary.parent
    env = os.environ.copy()
    for key in ("E6PAINT_WEB_DIST", "E6PAINT_PUBLIC_ORIGIN"):
        env.pop(key, None)
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        port = reservation.getsockname()[1]
    env.update(E6PAINT_PORT=str(port), E6PAINT_SERVER_DB=str(directory / "live.db"))
    env.pop("E6PAINT_API_TOKEN", None)
    failed = subprocess.run(
        [str(binary)], env=env, cwd=directory, capture_output=True, timeout=10,
    )
    if failed.returncode == 0 or b"E6PAINT_API_TOKEN" not in failed.stderr:
        raise RuntimeError("The packaged server started without an automation token")
    token = "release-smoke-local-token"
    env["E6PAINT_API_TOKEN"] = token

    def run(*args, request=None):
        result = subprocess.run(
            [str(binary), *args], env=env, cwd=directory, input=request,
            capture_output=True, encoding="utf-8", timeout=15,
        )
        if result.returncode:
            raise RuntimeError(f"Packaged server command {args} failed: {result.stderr}")
        return result.stdout

    def http(path, status=200, *, authenticated=False, payload=None, headers=None):
        headers = dict(headers or {})
        if authenticated:
            headers["Authorization"] = f"Bearer {token}"
        if payload is not None:
            headers["Content-Type"] = "application/json"
        connection = HTTPConnection("127.0.0.1", port, timeout=3)
        try:
            connection.request(
                "GET" if payload is None else "POST", path,
                body=None if payload is None else json.dumps(payload), headers=headers,
            )
            response = connection.getresponse()
            body = response.read()
            if response.status != status:
                raise RuntimeError(f"{path}: expected HTTP {status}, received {response.status}: {body[:500]!r}")
            return response.headers, body
        finally:
            connection.close()

    @contextmanager
    def serving():
        with tempfile.TemporaryFile() as logs, subprocess.Popen(
            [str(binary)], env=env, cwd=directory, stdout=logs, stderr=logs,
        ) as process:
            try:
                deadline = time.monotonic() + 10
                while True:
                    try:
                        http("/healthz")
                        break
                    except OSError:
                        if process.poll() is not None or time.monotonic() >= deadline:
                            raise RuntimeError("Packaged server did not start")
                        time.sleep(0.05)
                yield
            except Exception:
                logs.seek(0)
                print(logs.read().decode("utf-8", errors="replace"), file=sys.stderr)
                raise
            finally:
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait(timeout=5)

    with serving():
        if b"e6paint_canvas" not in http("/")[1]:
            raise RuntimeError("The packaged server did not serve the embedded editor")
        headers, body = http("/worker/render_worker_bg.wasm")
        if headers["Content-Type"] != "application/wasm" or not body.startswith(b"\0asm"):
            raise RuntimeError("The packaged server did not serve the embedded WebAssembly worker")
        http("/api/v1/schema", 401)
        http("/api/v1/schema", 403, authenticated=True, headers={"Origin": "https://example.org"})
        if json.loads(http("/api/v1/schema", authenticated=True)[1]) != json.loads(run("cli", "schema")):
            raise RuntimeError("The packaged CLI and HTTP schema differ")
        created = json.loads(run("cli", "create", json.dumps({
            "name": "release_smoke", "kind": "Rect",
            "bounds": {"min": {"x": 0, "y": 0}, "max": {"x": 120, "y": 80}},
        })))
        command = {"op": "search", "query": "@release_smoke"}
        expected = json.loads(http("/api/v1/command", authenticated=True, payload=command)[1])
        if [match["id"] for match in expected["matches"]] != [created["id"]]:
            raise RuntimeError("The embedded CLI and HTTP API did not share a board")
        request = {
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "board_command", "arguments": command},
        }
        rpc_headers = {"Mcp-Protocol-Version": "2025-11-25", "Accept": "application/json, text/event-stream"}
        http("/mcp", 401, payload=request, headers=rpc_headers)
        reply = json.loads(http("/mcp", authenticated=True, payload=request, headers=rpc_headers)[1])
        if reply["result"]["structuredContent"] != expected:
            raise RuntimeError("Streamable HTTP MCP did not read the CLI-created element")
        init = {
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "clientInfo": {"name": "release-smoke", "version": "1"},
                "capabilities": {},
            },
        }
        replies = run(
            "mcp", "--connect", request="".join(json.dumps(msg) + "\n" for msg in (init, request)),
        )
        reply = {value["id"]: value for value in map(json.loads, replies.splitlines())}[1]
        if reply["result"]["structuredContent"] != expected:
            raise RuntimeError("Stdio MCP did not read the CLI-created element")
        for extension in ("json", "e6p"):
            board = directory / f"editable.{extension}"
            run("cli", "save-board", str(board))
            if extension == "json" and json.loads(board.read_text(encoding="utf-8"))["version"] != 1:
                raise RuntimeError("CLI did not write the versioned JSON board")
            run("cli", "reset_local", '{"confirm":true}')
            run("cli", "open-board", "--replace", str(board))
            if json.loads(http("/api/v1/command", authenticated=True, payload=command)[1]) != expected:
                raise RuntimeError(f"The editable {extension} board did not round-trip")
        backup = directory / "backup.db"
        run("backup", str(backup))

    for restore in (False, True):
        if restore:
            env["E6PAINT_SERVER_DB"] = str(directory / "restored.db")
            run("restore", str(backup))
        with serving():
            saved = json.loads(http("/api/v1/command", authenticated=True, payload=command)[1])
            if saved != expected:
                raise RuntimeError("The SQLite snapshot did not survive restart or restore")

    env["E6PAINT_PUBLIC_ORIGIN"] = "https://paint.example.org"
    with serving():
        host = {"Host": "paint.example.org"}
        if b"account: true" not in http("/deployment.js", headers=host)[1]:
            raise RuntimeError("Public mode did not enable the Shauth account UI")
        if b'id="profile"' not in http("/me", headers=host)[1]:
            raise RuntimeError("The account page is missing")
        http("/rooms", 401, headers={**host, "Origin": env["E6PAINT_PUBLIC_ORIGIN"]}, payload={})
        http("/api/account/board", 401, headers=host)


def package(version: str, target: str, platform: str, product: str) -> Path:
    windows = platform.startswith("windows-")
    extension = ".exe" if windows else ""
    executable = product + extension
    suffix = "zip" if windows else "tar.gz"
    asset = Path("release-assets") / f"{product}-v{version}-{platform}.{suffix}"
    asset.parent.mkdir(exist_ok=True)

    with tempfile.TemporaryDirectory() as directory:
        scratch = Path(directory)
        shutil.copy2(Path("target") / target / "release" / executable, scratch / executable)
        (scratch / executable).chmod(0o755)
        entries = [
            (scratch / executable, executable),
            (Path("LICENSE"), "LICENSE"),
            (Path("crates/render/fonts/OFL.txt"), "Emoji-OFL.txt"),
            (Path("docs/releases.md"), "README.md"),
        ]
        if product == "e6paint-desktop":
            companion = "e6paint-server" + extension
            entries.append((Path("target") / target / "release" / companion, "services/" + companion))
        if windows:
            with zipfile.ZipFile(asset, "w", compression=zipfile.ZIP_DEFLATED) as archive:
                for path, name in entries:
                    archive.write(path, name)
            with zipfile.ZipFile(asset) as archive:
                archive.extractall(scratch / "extracted")
        else:
            with tarfile.open(asset, "w:gz") as archive:
                for path, name in entries:
                    archive.add(path, arcname=name)
            with tarfile.open(asset) as archive:
                archive.extractall(scratch / "extracted", filter="data")
        smoke(scratch / "extracted" / executable, product, version, platform)
        if product == "e6paint-desktop":
            local = scratch / "extracted" / "services" / companion
            if subprocess.check_output([local, "--version"], text=True).strip() != f"e6paint-server {version}":
                raise RuntimeError("The desktop local server has the wrong version")

    return asset


if __name__ == "__main__":
    version, target, platform = sys.argv[1:]
    for product in PRODUCTS:
        print(package(version, target, platform, product))
