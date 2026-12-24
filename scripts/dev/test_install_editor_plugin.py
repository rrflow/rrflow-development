"""The package made from `.ai/vscode/` is what the editor's installer needs."""

from __future__ import annotations

import json
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import install_editor_plugin as installer


def test_the_package_holds_the_plugin_without_its_tests(tmp_path: Path) -> None:
    archive = installer.pack(tmp_path)
    assert archive.name == "rrflow.rrflow-0.0.1.vsix"
    with zipfile.ZipFile(archive) as bundle:
        names = set(bundle.namelist())
        package = json.loads(bundle.read("extension/package.json"))
        manifest = bundle.read("extension.vsixmanifest").decode()
    assert {"[Content_Types].xml", "extension.vsixmanifest", "extension/extension.js"} <= names
    assert not [name for name in names if name.endswith(".test.js")]
    # Every module the entry file loads is in the package.
    entry = (installer.PLUGIN / "extension.js").read_text(encoding="utf-8")
    for line in entry.splitlines():
        if "require('./" in line:
            module = line.split("require('./")[1].split("'")[0]
            assert f"extension/{module}" in names, module
    assert f'Id="{package["name"]}"' in manifest and f'Publisher="{package["publisher"]}"' in manifest
    for step in package["contributes"]["walkthroughs"][0]["steps"]:
        assert f"extension/{step['media']['markdown']}" in names
