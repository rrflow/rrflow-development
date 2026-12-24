"""A request in words becomes one plugin link, or is refused."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import clyffy


def test_each_request_becomes_its_link() -> None:
    assert clyffy.link(["show", "agents"]) == "vscode://rrflow.rrflow/agents?which=last"
    assert clyffy.link(["show", "agents", "all"]) == "vscode://rrflow.rrflow/agents?which=all"
    assert clyffy.link(["show", "agents", "all", "10"]) == "vscode://rrflow.rrflow/agents?which=all&batch=10"
    assert clyffy.link(["show", "code", "rrflowdb"]) == "vscode://rrflow.rrflow/code?boundary=rrflowdb"
    assert clyffy.link(["show", "waiting"]) == "vscode://rrflow.rrflow/waiting"
    assert clyffy.link(["show", ".ai/plans/a b.md"]) == "vscode://rrflow.rrflow/present?path=.ai%2Fplans%2Fa+b.md"


@pytest.mark.parametrize(
    "words",
    [[], ["show"], ["hide", "agents"], ["show", "agents", "some"], ["show", "agents", "all", "7"], ["show", "code"]],
)
def test_what_is_not_understood_is_refused(words: list[str]) -> None:
    with pytest.raises(ValueError):
        clyffy.link(words)
    assert clyffy.main(words) == 2
