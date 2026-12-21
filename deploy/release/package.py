"""Package and exercise each native E6Paint executable on its target platform."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile


PRODUCTS = {"e6paint": "e6-app", "e6paint-cli": "e6paint-cli", "e6paint-mcp": "e6paint-mcp"}


def smoke(binary: Path, product: str, version: str) -> None:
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

    expected_version = f"{PRODUCTS[product]} {version}"
    if run("--version").strip() != expected_version:
        raise RuntimeError(f"{product} did not report {expected_version}")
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


def package(version: str, target: str, platform: str, product: str, program: str) -> Path:
    windows = platform.startswith("windows-")
    extension = ".exe" if windows else ""
    executable = product + extension
    source = program + extension
    suffix = "zip" if windows else "tar.gz"
    asset = Path("release-assets") / f"{product}-v{version}-{platform}.{suffix}"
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
        smoke(scratch / "extracted" / executable, product, version)

    return asset


if __name__ == "__main__":
    version, target, platform = sys.argv[1:]
    for product, program in PRODUCTS.items():
        print(package(version, target, platform, product, program))
