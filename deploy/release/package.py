"""Package the native editor and verify the CLI and MCP from the archive."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile


def smoke(binary: Path, version: str) -> None:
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

    schema = json.loads(run("schema"))
    if schema["type"] != "object" or not schema["oneOf"]:
        raise RuntimeError("The packaged CLI returned an invalid board command schema")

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
    output = run("mcp", request="".join(json.dumps(message) + "\n" for message in requests))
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


def package(version: str, target: str, platform: str) -> Path:
    windows = platform.startswith("windows-")
    executable = "e6paint.exe" if windows else "e6paint"
    source = "e6-app.exe" if windows else "e6-app"
    suffix = "zip" if windows else "tar.gz"
    asset = Path("release-assets") / f"e6paint-v{version}-{platform}.{suffix}"
    asset.parent.mkdir(exist_ok=True)

    with tempfile.TemporaryDirectory() as directory:
        scratch = Path(directory)
        shutil.copy2(Path("target") / target / "release" / source, scratch / executable)
        (scratch / executable).chmod(0o755)
        entries = [
            (scratch / executable, executable),
            (Path("LICENSE"), "LICENSE"),
            (Path("docs/releases.md"), "README.md"),
        ]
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
        smoke(scratch / "extracted" / executable, version)

    return asset


if __name__ == "__main__":
    print(package(*sys.argv[1:]))
