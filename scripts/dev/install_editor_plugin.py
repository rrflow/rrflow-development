#!/usr/bin/env python3
"""Install the editor plugin of `.ai/vscode/` into one VS Code profile.

A folder copied into the editor's extensions folder is seen only by the
default profile. A window that uses another profile (on the owner's machine
the project opens in one named "Dev") never loads it. This packs the plugin
as an installable package and hands it to the editor's own installer for the
named profile, which is the supported way.

    python scripts/dev/install_editor_plugin.py --profile Dev
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parents[2]
PLUGIN = ROOT / ".ai" / "vscode"
CONTENT_TYPES = {
    ".json": "application/json",
    ".js": "application/javascript",
    ".svg": "image/svg+xml",
    ".md": "text/markdown",
    ".vsixmanifest": "text/xml",
}


def shipped_files() -> list[Path]:
    """What the plugin runs from: everything but its tests."""
    files = []
    for path in sorted(PLUGIN.rglob("*")):
        if path.is_file() and path.suffix in CONTENT_TYPES and not path.name.endswith(".test.js"):
            files.append(path)
    return files


def manifest(package: dict) -> str:
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">\n'
        "<Metadata>"
        f'<Identity Language="en-US" Id="{escape(package["name"])}" Version="{escape(package["version"])}" '
        f'Publisher="{escape(package["publisher"])}"/>'
        f"<DisplayName>{escape(package['displayName'])}</DisplayName>"
        f'<Description xml:space="preserve">{escape(package.get("description", ""))}</Description>'
        "</Metadata>\n"
        '<Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>\n'
        "<Dependencies/>\n"
        '<Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" '
        'Addressable="true"/></Assets>\n'
        "</PackageManifest>\n"
    )


def content_types() -> str:
    defaults = "".join(
        f'<Default Extension="{suffix}" ContentType="{kind}"/>' for suffix, kind in CONTENT_TYPES.items()
    )
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        f'<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{defaults}</Types>\n'
    )


def pack(target: Path) -> Path:
    package = json.loads((PLUGIN / "package.json").read_text(encoding="utf-8"))
    archive = target / f"{package['publisher']}.{package['name']}-{package['version']}.vsix"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
        bundle.writestr("[Content_Types].xml", content_types())
        bundle.writestr("extension.vsixmanifest", manifest(package))
        for path in shipped_files():
            bundle.write(path, f"extension/{path.relative_to(PLUGIN).as_posix()}")
    return archive


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--profile", help="the editor profile to install into; omit for the default profile")
    parser.add_argument("--code", default=shutil.which("code") or "code", help="the editor's command")
    parser.add_argument("--pack-only", metavar="FOLDER", help="write the package there and install nothing")
    arguments = parser.parse_args(argv)
    if arguments.pack_only:
        print(pack(Path(arguments.pack_only)))
        return 0
    with tempfile.TemporaryDirectory() as folder:
        archive = pack(Path(folder))
        command = [arguments.code, "--install-extension", str(archive), "--force"]
        if arguments.profile:
            command += ["--profile", arguments.profile]
        print("running:", " ".join(command))
        return subprocess.run(command, check=False, shell=sys.platform == "win32").returncode


if __name__ == "__main__":
    raise SystemExit(main())
