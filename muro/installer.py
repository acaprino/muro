"""Install a built host adapter into a harness home, with the host's own command.

Each recipe is the adapter's own `INSTALL.md` made executable: the host's
command run with the home the caller names, or the host's config file edited
the way that document says. Nothing is invented here, and no recipe decides
*whether* to install: the caller (a person, or Shinatama) already did.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
from pathlib import Path
from typing import Any

from .adapters import MARKETPLACE_FILES

HARNESSES = ("claude-code", "codex", "opencode", "pi", "antigravity")

# The variables that point each host at a home. agy has none of its own: it reads its user home from
# USERPROFILE on Windows and HOME elsewhere (live run of agy 1.5.19, 2026-11-28).
_HOME_ENV = {"claude-code": ("CLAUDE_CONFIG_DIR",), "codex": ("CODEX_HOME",), "pi": ("PI_CODING_AGENT_DIR",),
             "antigravity": ("USERPROFILE", "HOME")}


def _marketplace_names(adapter: Path, harness: str) -> tuple[str, str]:
    """(marketplace name, plugin name) from the adapter's own manifest."""
    path = adapter / MARKETPLACE_FILES[harness]
    document = json.loads(path.read_text(encoding="utf-8"))
    plugins = document.get("plugins") or []
    plugin = plugins[0].get("name") if plugins and isinstance(plugins[0], dict) else None
    market = document.get("name")
    if not isinstance(market, str) or not isinstance(plugin, str):
        raise ValueError(f"{path} does not name its marketplace and plugin")
    return market, plugin


def _run_host(command: list[str], harness: str, home: Path, tolerate_existing: bool = False) -> str | None:
    env = os.environ.copy()
    for name in _HOME_ENV[harness]:
        env[name] = str(home)
    if shutil.which(command[0]) is None:
        raise ValueError(f"{command[0]} is not on PATH; install the {harness} CLI or run the adapter's INSTALL.md yourself")
    result = subprocess.run(command, env=env, capture_output=True, text=True, timeout=300)
    if result.returncode:
        detail = (result.stderr or result.stdout).strip()
        # Re-running an install must not fail on its own earlier work ("design for
        # the second time"): a marketplace that is already registered is kept.
        if tolerate_existing and "already" in detail.lower():
            return f"already present, kept: {' '.join(command)}"
        raise ValueError(f"{' '.join(command)} failed: {detail}")
    return None


def _opencode_config(home: Path) -> Path:
    """An existing config wins; a fresh home gets the user-level path the
    adapter's INSTALL.md names (`.config/opencode/opencode.json`): a bare
    `opencode.json` is the project-config form and OpenCode may never read it
    in a home directory."""
    named = home / "opencode.json"
    nested = home / ".config" / "opencode" / "opencode.json"
    if named.is_file():
        return named
    return nested


def install_adapter(adapter_dir: Path, harness: str, home: Path) -> list[str]:
    """Install one built adapter into one harness home. Returns what was done."""
    adapter = adapter_dir.resolve()
    if harness not in HARNESSES:
        raise ValueError(f"harness must be one of {', '.join(HARNESSES)}")
    if not (adapter / "INSTALL.md").is_file():
        raise ValueError(f"{adapter} is not a built adapter (no INSTALL.md); build the release first")
    home = home.resolve()
    home.mkdir(parents=True, exist_ok=True)
    done: list[str] = []

    if harness == "claude-code":
        market, plugin = _marketplace_names(adapter, harness)
        kept = _run_host(["claude", "plugin", "marketplace", "add", str(adapter)], harness, home,
                         tolerate_existing=True)
        done.append(kept or f"claude plugin marketplace add {adapter} (CLAUDE_CONFIG_DIR={home})")
        _run_host(["claude", "plugin", "install", f"{plugin}@{market}"], harness, home)
        done.append(f"claude plugin install {plugin}@{market}")
        return done

    if harness == "codex":
        market, plugin = _marketplace_names(adapter, harness)
        kept = _run_host(["codex", "plugin", "marketplace", "add", str(adapter)], harness, home,
                         tolerate_existing=True)
        done.append(kept or f"codex plugin marketplace add {adapter} (CODEX_HOME={home})")
        _run_host(["codex", "plugin", "add", f"{plugin}@{market}"], harness, home)
        done.append(f"codex plugin add {plugin}@{market}")
        return done

    if harness == "pi":
        _run_host(["pi", "install", str(adapter)], harness, home)
        done.append(f"pi install {adapter} (PI_CODING_AGENT_DIR={home})")
        return done

    if harness == "antigravity":
        # agy replaces an earlier install of the same plugin, so a second run needs no tolerance.
        _run_host(["agy", "plugin", "install", str(adapter)], harness, home)
        name = json.loads((adapter / "plugin.json").read_text(encoding="utf-8")).get("name", adapter.name)
        if not (home / ".gemini" / "config" / "plugins" / name / "plugin.json").is_file():
            raise ValueError(f"agy reported an install, but {home} has no .gemini/config/plugins/{name}: for "
                             "antigravity --home is the user home that holds .gemini, not the .gemini folder")
        done.append(f"agy plugin install {adapter} (USERPROFILE and HOME={home})")
        return done

    # opencode: its INSTALL.md is a config edit, not a command.
    config_path = _opencode_config(home)
    document: dict[str, Any] = {}
    if config_path.is_file():
        document = json.loads(config_path.read_text(encoding="utf-8"))
        if not isinstance(document, dict):
            raise ValueError(f"{config_path} is not a JSON object; not touching it")
    plugins = document.get("plugins")
    if plugins is None:
        plugins = []
    if not isinstance(plugins, list):
        raise ValueError(f"{config_path} has a non-list `plugins`; not touching it")
    url = adapter.as_uri()
    if url not in plugins:
        plugins.append(url)
    document["plugins"] = plugins
    config_path.parent.mkdir(parents=True, exist_ok=True)
    config_path.write_text(json.dumps(document, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    done.append(f"added {url} to plugins in {config_path}")
    return done
