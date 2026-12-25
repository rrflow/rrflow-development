#!/usr/bin/env python3
"""Show something in the RRFlow editor plugin, from a terminal or a chat.

    python scripts/dev/clyffy.py show agents            the AGENTS.md edited last
    python scripts/dev/clyffy.py show agents all        every one, each in its own window
    python scripts/dev/clyffy.py show agents all 10     in batches of 5, 10 or 20, or "all"
    python scripts/dev/clyffy.py show code rrflowdb     the real code of a part
    python scripts/dev/clyffy.py show waiting           what waits for the owner's answer
    python scripts/dev/clyffy.py show .ai/plans/x.md    one page

It only builds a link and hands it to the editor; the plugin in `.ai/vscode/`
does the work and refuses anything it does not list.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
from urllib.parse import urlencode

LINK = "vscode://rrflow.rrflow"
USAGE = "usage: clyffy show agents [all [5|10|20|all]] | show code <part> | show waiting | show <page under .ai/>"


def link(words: list[str]) -> str:
    """The plugin link for a request, or raise ValueError with what was not understood."""
    if not words or words[0] != "show" or len(words) < 2:
        raise ValueError(USAGE)
    what, rest = words[1], words[2:]
    if what == "agents":
        if not rest:
            return f"{LINK}/agents?which=last"
        if rest[0] != "all" or len(rest) > 2:
            raise ValueError(USAGE)
        query = {"which": "all"}
        if len(rest) == 2:
            if rest[1] not in {"5", "10", "20", "all"}:
                raise ValueError("a batch is 5, 10, 20 or all")
            query["batch"] = rest[1]
        return f"{LINK}/agents?{urlencode(query)}"
    if what == "code" and len(rest) == 1:
        return f"{LINK}/code?{urlencode({'boundary': rest[0]})}"
    if what == "waiting" and not rest:
        return f"{LINK}/waiting"
    if what.endswith(".md") and not rest:
        return f"{LINK}/present?{urlencode({'path': what})}"
    raise ValueError(USAGE)


def main(argv: list[str] | None = None) -> int:
    words = list(sys.argv[1:] if argv is None else argv)
    try:
        target = link(words)
    except ValueError as error:
        print(error)
        return 2
    code = shutil.which("code")
    if code is None:
        print(f"the editor's command `code` was not found; open this link yourself: {target}")
        return 1
    done = subprocess.run([code, "--open-url", target], check=False, shell=sys.platform == "win32")
    print(f"asked the editor to open {target}" if done.returncode == 0 else f"the editor refused {target}")
    return done.returncode


if __name__ == "__main__":
    raise SystemExit(main())
