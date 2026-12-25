---
description: Show something in the RRFlow editor plugin (agents, code, what is waiting, a page)
argument-hint: show agents [all [5|10|20|all]] | show code <part> | show waiting | show <page>
allowed-tools: Bash(python scripts/dev/clyffy.py:*)
---

Run `python scripts/dev/clyffy.py $ARGUMENTS` from the repository root and report the one line it prints. Do nothing else. This file holds no rule: the script and the plugin in `.ai/vscode/` own what is shown.
