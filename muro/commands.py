"""Commands the user types: structure checks and the host-neutral text of each (ADR-0044).

The harmonizing AI declares them in `delivery.json` (`commands`) and records what a source's own command became
with the form `command`. Python checks shape and names; it never chooses a command, a name or a capability.
Running a command hands its request to the package's own skill, focused on its capabilities, so the coordinator
classifies and runs it like any other request. Host evidence: docs/verification/2026-12-05-host-command-forms.md.
"""
from __future__ import annotations

import re
from typing import Any

from .core import SLUG_PATTERN
from .entries import MAX_DESCRIPTION

KEYS = {"name", "description", "task", "capabilities", "reason"}
OPTIONAL = {"argument_hint"}
MAX_HINT = 80
ARGUMENTS = "$ARGUMENTS"
# What a host rewrites in a command's text before the model reads it: Claude Code's `$ARGUMENTS`, `$N`,
# `${...}` and `` !` `` (a shell line it runs), Pi's `$1`, `$@` and `${@:N}`, OpenCode's `$ARGUMENTS`. The AI's
# description and task reach the body verbatim, so they hold none ("$5" became "" in Pi 1.4.0).
HOST_SYNTAX = re.compile(r"\$(?:\d|@|\{|ARGUMENTS)|!`")
# What the user types on each host that carries commands; `{plugin}` is the plugin's slug.
TYPED = {
    "claude-code": "/{plugin}:{name}",
    "codex": "${plugin}:{name}",
    "vscode-copilot": "/{name}",
    "pi": "/{name}",
    "opencode": "/{name}",
}
# The hosts whose own form replaces `$ARGUMENTS` (OpenCode's through this plugin's code). Elsewhere the user's
# words reach the model as their own message, and a literal placeholder would reach it too.
SUBSTITUTED = {"claude-code", "pi", "opencode"}
EVIDENCE = {
    "claude-code": ("Run live on Claude Code 2.1.337: the typed command reached the package's skill with the "
                    "words after it. That the model is not offered it is read in the documentation."),
    "codex": ("Type it as shown, or pick it in `/skills`. Codex does not offer it to the model (`agents/openai.yaml`, "
              "`allow_implicit_invocation: false`), which does not lock the model out. Read in Codex's source at "
              "0.174.0; not run live."),
    "vscode-copilot": "Read in VS Code's documentation and source at 1.149.0; not run live.",
    "pi": "Read in Pi's bundled documentation and code at 1.4.0; not run live.",
    "opencode": ("Registered through OpenCode's plugin command API when the host offers it, read in its "
                 "documentation for 2.2.5; not run live. Without that API the plugin warns once and starts "
                 "without its commands."),
}
UNCARRIED = {
    "hermes": ("a Hermes plugin command runs Python and shows its text to the user; it reaches the model only "
               "with a grant in the user's own configuration, and a Hermes skill is always offered to the model"),
    "antigravity": ("Antigravity plugins have no commands, and the key that keeps a skill from the model is "
                    "undocumented and unproven on a plugin skill; a skill the model could pick would compete "
                    "with this package's coordinator"),
}


def declared(document: Any) -> list[Any]:
    """The commands a delivery document declares, and no other; a malformed document declares none here, and
    `shape_errors` says why."""
    commands = document.get("commands") if isinstance(document, dict) else None
    return commands if isinstance(commands, list) else []


def _text(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


def _line(value: Any) -> bool:
    """Nonempty text on one line: no line break of any kind, which would end a frontmatter value."""
    return _text(value) and len(value.splitlines()) == 1


def _command_errors(command: Any, known: set[str], names: set[str]) -> list[str]:
    if not isinstance(command, dict) or not KEYS <= set(command) or set(command) - KEYS - OPTIONAL:
        return ["each command requires exactly name, description, task, capabilities and reason, "
                "and may add argument_hint"]
    name, description, members = command["name"], command["description"], command["capabilities"]
    if not _text(name):
        return ["command name must be nonempty text"]
    errors = [f"duplicate command name: {name}"] if name in names else []
    names.add(name)
    if not _line(description):
        errors.append(f"command {name}: description must be one nonempty line")
    elif len(description) > MAX_DESCRIPTION:
        errors.append(f"command {name}: description exceeds {MAX_DESCRIPTION} characters")
    for field in ("task", "reason"):
        if not _text(command[field]):
            errors.append(f"command {name}: {field} must be nonempty text")
    for field in ("description", "task"):
        if isinstance(command[field], str) and HOST_SYNTAX.search(command[field]):
            errors.append(f"command {name}: {field} holds text a host rewrites ($ followed by a digit, @, {{ or "
                          "ARGUMENTS, or !`); write the amount or the words another way")
    hint = command.get("argument_hint", "")
    if "argument_hint" in command and (not _line(hint) or len(hint) > MAX_HINT):
        errors.append(f"command {name}: argument_hint must be one line of at most {MAX_HINT} characters")
    if not isinstance(members, list) or not members or any(not isinstance(m, str) for m in members):
        return errors + [f"command {name}: capabilities must be a nonempty list of capability ids"]
    if len(set(members)) != len(members):
        errors.append(f"command {name}: duplicate capability")
    errors += [f"command {name}: unknown capability {member}" for member in members if member not in known]
    return errors


def shape_errors(document: dict[str, Any], known: set[str], decided: list[tuple[str, list[str]]]) -> list[str]:
    """Shape and references of `commands`; `decided` holds each decision with form `command` as its source and
    targets, and one declared command must start all the targets of each."""
    commands = document.get("commands", [])
    if "commands" in document and (not isinstance(commands, list) or not commands):
        return ["commands must be a nonempty array (leave the key out when the package declares none)"]
    errors: list[str] = []
    names: set[str] = set()
    for command in commands:
        errors += _command_errors(command, known, names)
    started = [set(command["capabilities"]) for command in commands if isinstance(command, dict)
               and isinstance(command.get("capabilities"), list)
               and all(isinstance(member, str) for member in command["capabilities"])]
    errors += [f"the command decision of {source} targets {', '.join(targets)}, but no one declared command "
               "starts all of them" for source, targets in decided if not any(set(targets) <= s for s in started)]
    return errors


def name_errors(document: dict[str, Any] | None, plugin: dict[str, Any], entries: dict[str, Any] | None) -> list[str]:
    """A command's name is a skill or command name on its host: prefixed, and never another skill's."""
    prefix = plugin.get("command", "") if isinstance(plugin, dict) else ""
    listed = entries.get("entries") if isinstance(entries, dict) else None
    # A malformed entries document is `validate_entries`' to report.
    entry_names = {entry["name"] for entry in (listed if isinstance(listed, list) else [])
                   if isinstance(entry, dict) and isinstance(entry.get("name"), str)}
    errors = []
    for command in declared(document):
        name = command.get("name") if isinstance(command, dict) else None
        if not isinstance(name, str):
            continue   # `shape_errors` reports it
        if not SLUG_PATTERN.fullmatch(name):
            errors.append(f"command name must be kebab-case: {name}")
        elif not name.startswith(f"{prefix}-"):
            # The prefix also keeps a name from every host's built-in command and from the umbrella skill.
            errors.append(f"command name {name} must start with '{prefix}-' so it cannot collide with other skills")
        elif name in entry_names:
            errors.append(f"command name {name} is already an entry's name")
    return errors


def body(plugin: dict[str, Any], command: dict[str, Any], host: str) -> str:
    """What the model reads when the user runs the command: a handoff to the package's own skill."""
    words = (f"What the user typed after the command, if anything, refines it: {ARGUMENTS}" if host in SUBSTITUTED
             else "The words the user typed with the command, if any, refine it.")
    return (f"# {command['name']}\n\n{command['description']}\n\n"
            f"The user ran this command to ask {plugin['name']} for this work:\n\n{command['task']}\n\n{words}\n\n"
            f"Invoke the `{plugin['command']}` skill now and follow it from its step 1, with "
            f"`--focus {','.join(command['capabilities'])}` and this request, refined by the user's words, as the "
            "task. It classifies and runs the request like any other.\n")


def install_note(document: dict[str, Any] | None, host: str, plugin: dict[str, Any]) -> str:
    """The commands of this release on this host: what the user types, or why the host carries none."""
    commands = declared(document)
    if not commands:
        return ""
    if host in UNCARRIED:
        names = ", ".join(f"`{command['name']}`" for command in commands)
        return (f"\n\n**Commands.** This package declares the commands {names}, and this adapter carries none of "
                f"them: {UNCARRIED[host]}. Ask for the same work in words.")
    lines = "\n".join(f"- `{TYPED[host].format(plugin=plugin['slug'], name=command['name'])}`: "
                      f"{command['description']}" for command in commands)
    return (f"\n\n**Commands.** Typed by the user; the model is not offered them. Each hands its request, with the "
            f"words typed after it, to the `{plugin['command']}` skill.\n\n{lines}\n\n{EVIDENCE[host]}")
