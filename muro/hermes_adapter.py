"""Emit a native Hermes plugin; the host owns prompt assembly and permissions."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import shutil


_REGISTER_SKILLS = '''"""Generated native Hermes registration. No work runs until the host loads it."""
from pathlib import Path


def register(ctx):
    root = Path(__file__).resolve().parent
    for skill in sorted((root / "skills").glob("*/SKILL.md")):
        ctx.register_skill(skill.parent.name, skill)
'''


# Hermes accepts at most 4,000 characters in one system prompt section and 8,000 in all of
# them, and skips what is over (hermes_cli/plugins_dispatch.py, read at upstream 34ecc0fa,
# 2026-11-12). A longer policy keeps its words and changes channel: `pre_llm_call`, whose
# return the host appends to the turn's user message and replays with it.
_SECTION_LIMIT = 4000
# The host spills one hook return over `hooks.output_spill.max_chars` (default 10,000) to disk.
_PIECE_LIMIT = 8000

_TURN_HOOK = '''
    pieces = []
    for paragraph in policy.strip().split("\\n\\n"):
        if pieces and len(pieces[-1]) + 2 + len(paragraph) <= %d:
            pieces[-1] += "\\n\\n" + paragraph
        else:
            pieces.append(paragraph)

    def sent(piece, history):
        for message in history or ():
            if not isinstance(message, dict):
                continue
            for value in (message.get("api_content"), message.get("content")):
                parts = value if isinstance(value, list) else [value]
                for part in parts:
                    text = part.get("text") if isinstance(part, dict) else part
                    if isinstance(text, str) and piece in text:
                        return True
        return False

    def deliver(piece):
        # Once per session, and again when compression dropped it; never the same text twice.
        def policy_context(conversation_history=None, **_):
            return None if sent(piece, conversation_history) else {"context": piece}
        return policy_context

    for piece in pieces:
        ctx.register_hook("pre_llm_call", deliver(piece))
''' % _PIECE_LIMIT


def write_hermes_servers(root: Path, plugin: dict, mcp: dict, release: Path, source_ids: set[str]) -> None:
    """A portable Agent Plugins package that carries the declared MCP servers and the files they start from.

    Hermes reads `mcp.json` only from a package whose one manifest is `plugin.json`: beside a native
    `plugin.yaml` it is ignored (hermes_cli/plugin_validate.py, read at v0.23.1, 2026-11-21). The native
    plugin keeps the skills and the policy, which a portable package cannot register. An installed
    package is its own root, so it holds its own copy of each serving source's files, with the license
    of each and the release's notice.
    """
    root.mkdir()
    manifest = {"$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
                "name": plugin["slug"] + "-mcp", "version": plugin["version"],
                "description": f"{plugin['name']}: MCP servers of the unified plugin"}
    (root / "plugin.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    (root / "mcp.json").write_text(json.dumps(mcp, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    (root / "LICENSES").mkdir()
    shutil.copy2(release / "NOTICE.md", root / "NOTICE.md")
    for source in sorted(source_ids):
        shutil.copy2(release / "LICENSES" / f"{source}.txt", root / "LICENSES" / f"{source}.txt")
        if (release / "scripts" / source).is_dir():
            shutil.copytree(release / "scripts" / source, root / "scripts" / source)


_REMINDER_HOOK = '''
    reminder = (root / "reminder.md").read_text(encoding="utf-8").strip()
    _state_folder = %r
    _plugin_name = %r

    def active_anchor():
        import json as _json
        try:
            state = _json.loads((Path.cwd() / _state_folder / "state.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return ""
        if not isinstance(state, dict) or state.get("map_status") != "active":
            return ""
        map_id, task, plan = state.get("map_id"), state.get("task"), state.get("plan")
        if not isinstance(map_id, str) or not isinstance(task, str) or not isinstance(plan, list):
            return ""
        excerpt = " ".join(task.split())[:120]
        steps = ", ".join(s for s in plan if isinstance(s, str))
        outputs = state.get("outputs") if isinstance(state.get("outputs"), dict) else {}
        return (f"Active {_plugin_name} map {map_id}: task {excerpt!r}; plan {steps} "
                f"({len(outputs)} outputs recorded). Run resume or amend before changing plan.")

    def turn_reminder_hook(conversation_history=None, **_):
        anchor = active_anchor()
        if not conversation_history and not anchor:
            return None
        return {"context": f"{reminder}\\n{anchor}" if anchor else reminder}

    register_hook = getattr(ctx, "register_hook", None)
    if callable(register_hook):
        register_hook("pre_llm_call", turn_reminder_hook)
'''


def write_hermes_adapter(root: Path, plugin: dict, has_policy: bool, *, reminder: str = "") -> None:
    """Package existing skills, declared policy and optional in-process turn reminder without touching host state."""
    manifest = {
        "name": plugin["slug"],
        "version": plugin["version"],
        "description": f"{plugin['name']} - unified multi-host coordinator plugin",
        "author": "Muro contributors",
    }
    # JSON is a YAML subset; generation needs no YAML library or host dependencies.
    (root / "plugin.yaml").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    registration = _REGISTER_SKILLS
    if reminder:
        (root / "reminder.md").write_text(reminder, encoding="utf-8", newline="")
    if has_policy:
        section_id = plugin["slug"] + ".always-on"
        if len(section_id) > 128:
            # Hermes bounds IDs; retain readable identity without merging long shared prefixes.
            suffix = "." + hashlib.sha256(plugin["slug"].encode("utf-8")).hexdigest() + ".always-on"
            section_id = plugin["slug"][:128 - len(suffix)] + suffix
        registration += f'''
    register_section = getattr(ctx, "register_system_prompt_section", None)
    if not callable(register_section):
        import warnings
        warnings.warn(
            {plugin["name"] + " always-on policy is not active: upgrade Hermes to a version with " + "register_system_prompt_section, then reload the plugin and start a new session. " + "The packaged skills remain available."!r},
            RuntimeWarning, stacklevel=2,
        )
    else:
        # The build already bounded the policy (one allowance per contributing source); never cut it here.
        policy = (root / "policy.md").read_text(encoding="utf-8")
        if len(policy) <= {_SECTION_LIMIT}:
            register_section({section_id!r}, policy, position="after_memory", max_chars={_SECTION_LIMIT})
        else:
''' + "\n".join(("        " + line if line else "") for line in _TURN_HOOK.splitlines()) + "\n"
    if reminder:
        registration += _REMINDER_HOOK % ("." + plugin["slug"], plugin["name"])
    (root / "__init__.py").write_text(registration, encoding="utf-8", newline="\n")
