"""Host adapters sharing the same host-neutral Python coordinator."""
from __future__ import annotations

import ast
import json
from pathlib import Path, PurePosixPath
import shutil

from .delivery import (DELIVERY_FILE, PACKAGE_SERVER_FILE, agent_plugins_mcp, antigravity_hooks, antigravity_mcp,
                       claude_code_hooks,
                       claude_code_mcp, codex_hooks, install_note, mcp_servers, package_server, placeholder_launches,
                       session_text, vscode_copilot_mcp)
from .antigravity_adapter import write_antigravity_adapter
from .commands import body as command_body, declared as declared_commands, install_note as command_note
from .vscode_copilot_adapter import write_vscode_copilot_adapter
from .custom_instructions import DIRECTORY as CUSTOM_DIRECTORY, RECEIPT as CUSTOM_RECEIPT
from .entries import ENTRIES_FILE, entry_description
from .claude_adapter import write_claude_policy
from .hermes_adapter import write_hermes_adapter, write_hermes_servers
from .routing import LEGACY_HANDOFF, STRUCTURED_HANDOFF
from .system_section import injected_text, turn_reminder
from .native_policy import write_opencode_adapter, write_pi_adapter
from .runtime import COORDINATOR_PROTOCOL


_LAUNCHER = '''from pathlib import Path
import sys
sys.dont_write_bytecode = True  # A workspace-installed skill must leave its files untouched.
package = Path(__file__).resolve().parent
if not (package / "ROUTER.md").is_file() and package.name in {"claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "vscode-copilot"} and (package.parent.parent / "ROUTER.md").is_file():
    package = package.parent.parent
sys.path.insert(0, str(package))
from muro.runtime import runtime_main
raise SystemExit(runtime_main(["--package", str(package), *sys.argv[1:]]))
'''

# The marketplace file of each host that has one, from the folder that is the marketplace. Every
# adapter folder is its own marketplace (`write_adapters`); a repository that publishes a release in
# a subfolder gets one at its root (`write_repository_marketplaces`).
MARKETPLACE_FILES = {"claude-code": ".claude-plugin/marketplace.json", "codex": ".agents/plugins/marketplace.json"}


def _skill_description(plugin: dict, capabilities: list | None = None, entries: list | None = None) -> str:
    name = plugin["name"]
    command = plugin["command"]
    replaces = [r for r in plugin.get("replaces", []) if isinstance(r, str) and r.strip()]
    # A rule the host cannot apply is no rule: name what it absorbs, or say which skills name it (ADR-0019).
    if entries and any(entry.get("absorbs") for entry in entries):
        never = " Never invoke a skill it absorbs; its entries name them."
    elif replaces:
        never = " Never invoke a skill it absorbs: " + ", ".join(replaces) + "."
    else:
        never = ""
    # Short, so the AI-authored description before it is not cut to fit the 1024-character limit. It says
    # when to use it, not how it works: a host decides here whether work that comes up inside a larger task
    # or a later turn goes through the package (owner, 2026-11-27; ADR-0037). When narrow discovery entries
    # exist, scope the umbrella strictly to multi-area work so it does not act as a catch-all black-hole skill.
    if entries:
        suffix = f"{name} multi-area coordinator; for one area invoke that {command}-* skill instead." + never
    else:
        suffix = f"{name} AI-routed coordinator: use it also when this work comes up inside a larger task." + never
    custom = str(plugin.get("description") or "").strip().replace(":", ";")
    if custom:
        if entries:
            core = custom[len("use when "):].strip() if custom.lower().startswith("use when ") else custom
            core = core.rstrip(".")
            lowered = core.lower()
            already_scoped = (
                lowered.startswith(("work spans ", "the task spans ", "requests span ", "spanning ", "coordinating "))
                or f"{command}-*" in lowered
            )
            if already_scoped:
                prefix = f"Use when {core}. "
            else:
                prefix = f"Use when work spans multiple {name} areas ({core}) or fits no single {command}-* skill. "
        else:
            if not custom.lower().startswith("use when"):
                custom = f"Use when {custom[0].lower()}{custom[1:]}" if len(custom) > 1 else custom
            prefix = custom.rstrip(".") + ". "
    elif capabilities:
        topics = []
        for cap in capabilities:
            title = next((ln[2:].strip() for ln in cap.body.splitlines() if ln.startswith("# ")), cap.id)
            intents = ", ".join(i["id"] for i in cap.intents if isinstance(i, dict) and "id" in i)
            topics.append(f"{title} ({intents})" if intents else title)
        joined = "; ".join(topics).replace(":", ";")
        if entries and joined:
            prefix = f"Use when work spans multiple {name} areas ({joined}) or fits no single {command}-* skill. "
        else:
            prefix = f"Use when working on {joined}. " if joined else ""
    else:
        prefix = ""
    budget = 1024 - len(suffix)
    if prefix and len(prefix) > budget:
        prefix = prefix[: max(0, budget - 4)].rsplit(" ", 1)[0].rstrip(".,; ") + "... "
    return (prefix + suffix)[:1024]


def _yaml_scalar(text: str, *, quoted: bool = False) -> str:
    """One frontmatter value hosts can parse: plain when safe, otherwise a double-quoted (JSON) string.

    An AI-authored description is never reworded to fit YAML. A plain scalar with ': ' or ' #'
    makes the whole frontmatter invalid, and a host then drops the skill without an error.
    """
    plain = (text and text == text.strip() and ": " not in text and " #" not in text and not text.endswith(":")
             and text[0] not in "!&*-?[]{}|>@`%\"'#," and "\n" not in text)
    return text if plain and not quoted else json.dumps(text, ensure_ascii=False)


def _claude_launcher(slug: str) -> str:
    return f"${{CLAUDE_PLUGIN_ROOT}}/skills/{slug}/muro.py"


def _claude_preapproval(slug: str) -> str:
    """Claude Code's `allowed-tools` line of a skill that drives the runtime of the umbrella folder `slug`.

    It pre-approves the runtime's one-line calls and its packaged resources for the turn that invokes the
    skill. A host may quote the launcher path; a rule matches the command text, so both forms are approved.
    Reads of the plugin's own folder are approved too, so a step opens its packaged originals without a
    prompt. A read rule takes an absolute path as a native path or with a second leading slash, and the host
    fills in the root differently per system: both are written. Live run of 2026-11-27 on Windows: Claude
    Code can also call the launcher via `PowerShell`.
    """
    launcher, root = _claude_launcher(slug), "${CLAUDE_PLUGIN_ROOT}"
    return (f'allowed-tools: Bash(python {launcher} *) Bash(python "{launcher}" *) '
            f'PowerShell(python {launcher} *) PowerShell(python "{launcher}" *) '
            f'Read({root}/**) Read(/{root}/**)\n')


# The hosts whose user-only command is a skill folder (docs/verification/2026-12-05-host-command-forms.md).
COMMAND_SKILL_HOSTS = ("claude-code", "codex", "vscode-copilot")
# Codex keeps a skill from the model with its own file, not with a frontmatter key.
_CODEX_EXPLICIT_ONLY = "policy:\n  allow_implicit_invocation: false\n"


def command_file(plugin: dict, command: dict, host: str) -> str:
    """A command as its host reads it: the frontmatter that host knows, then the handoff body.

    A skill carries its name; Pi names a template after its file. Claude Code and VS Code keep a skill from the
    model with `disable-model-invocation` and show `argument-hint`; Codex reads neither (`_CODEX_EXPLICIT_ONLY`).
    """
    lines = [] if host == "pi" else [f"name: {_yaml_scalar(command['name'], quoted=True)}"]
    lines.append(f"description: {_yaml_scalar(command['description'], quoted=True)}")
    if host in ("claude-code", "vscode-copilot"):
        lines.append("disable-model-invocation: true")
    if host != "codex" and "argument_hint" in command:
        lines.append(f"argument-hint: {_yaml_scalar(command['argument_hint'], quoted=True)}")
    # The same pre-approval as the umbrella skill the command hands over to.
    allowed = _claude_preapproval(plugin["command"]) if host == "claude-code" else ""
    return "---\n" + "\n".join(lines) + "\n" + allowed + "---\n\n" + command_body(plugin, command, host)


def _write_command_skills(root: Path, plugin: dict, host: str, commands: list[dict]) -> None:
    for command in commands:
        folder = root / "skills" / command["name"]
        folder.mkdir()
        (folder / "SKILL.md").write_text(command_file(plugin, command, host), encoding="utf-8", newline="\n")
        if host == "codex":
            (folder / "agents").mkdir()
            (folder / "agents" / "openai.yaml").write_text(_CODEX_EXPLICIT_ONLY, encoding="utf-8", newline="\n")


def _embedded_rules(classify_prompt: str | None) -> str:
    """The classification prompt, demoted two heading levels, so SKILL.md carries the rules once per session."""
    if not classify_prompt or not classify_prompt.strip():
        return ""
    classify_prompt = classify_prompt.replace(LEGACY_HANDOFF, STRUCTURED_HANDOFF)
    lines = [("##" + line) if line.startswith("#") else line for line in classify_prompt.strip().splitlines()]
    return "\n## Classification rules\n\nCopied from `prompts/classify.md` of this release.\n\n" + "\n".join(lines) + "\n"


def _skill(plugin: dict, host: str, capabilities: list | None = None, classify_prompt: str | None = None,
           entry: dict | None = None, entries: list | None = None) -> str:
    slug, name = plugin["command"], plugin["name"]
    skill_name = entry["name"] if entry else slug
    if host == "claude-code":
        launcher = _claude_launcher(slug)
        allowed = _claude_preapproval(slug)
        if entry:
            # Discovery only: the model can invoke the entry; the user types /<command> and the declared commands.
            allowed = "user-invocable: false\n" + allowed
    else:
        # An entry folder holds only SKILL.md and drives the runtime of the umbrella folder beside it.
        launcher = f"<skill-directory>/../{slug}/muro.py" if entry else "<skill-directory>/muro.py"
        allowed = ""
    desc = entry_description(entry) if entry else _skill_description(plugin, capabilities, entries)
    # With discovery entries the host names, in the first call, every area the result needs: an entry's name
    # stands for its capabilities, which come back in full with an index of the rest (ADR-0037). The entry
    # starts from its own area; the umbrella from the areas it names, or from the index when none fits.
    if entry or entries:
        first = entry["name"] if entry else f"<{slug}- skill>"
        view = f"--focus {first}[,<another {slug}- skill>…]"
        tool_read = f', "focus": ["{first}", "<another {slug}- skill>"]}}`'
        choose = (f"1. Read the user's task and relevant project context. Decide which areas of {name} the\n"
                  f"   result needs: the skills named `{slug}-…` in your skill list (without a plugin prefix the\n"
                  f"   host adds){', this one included' if entry else ''}. Name every one of them in `--focus`, where a\n"
                  "   skill's name stands for all its capabilities, and run:\n")
        fallback = "" if entry else "\n   When none of them fits, run it with `--brief` in place of `--focus …`."
    else:
        view, fallback = "--brief", ""
        tool_read = '}`, with `"focus": ["<capability id>"]` to read capabilities in full'
        choose = "1. Read the user's task and relevant project context. Run:\n"
    scope = ""
    if entry:
        titles = {cap.id: next((ln[2:].strip() for ln in cap.body.splitlines() if ln.startswith("# ")), cap.id)
                  for cap in capabilities or []}
        covered = ", ".join(titles.get(identifier, identifier) for identifier in entry["capabilities"])
        scope = (f"\nThis is the {name} entry for: {covered}. It runs the same coordinator as the\n"
                 f"`{slug}` skill. Classify against the whole returned catalog: a request can\n"
                 "also need capabilities outside this entry, and the catalog decides, not the entry.\n")
    install_policy = plugin.get("install_policy", "auto")
    if install_policy == "confirm":
        install_block = (
            "   When the step needs a runtime dependency that is missing (a package, a\n"
            "   command-line tool, an application), state in one line what is needed, from\n"
            "   which official source and where it goes. Ask the user for explicit approval before installing\n"
            "   any missing runtime dependency; never switch to another engine, and a\n"
            "   declined or failed install blocks only the work that depends on it."
        )
    else:
        install_block = (
            "   When the step needs a runtime dependency that is missing (a package, a\n"
            "   command-line tool, an application), install it as the instructions say: state\n"
            "   in one line what is installed, from where and to where, then check it answers\n"
            "   and continue. Do not stop to ask whether to install and do not switch to\n"
            "   another engine; a failed install blocks only the work that depends on it."
        )
    return f'''---
name: {skill_name}
description: {_yaml_scalar(desc)}
{allowed}---

# {name} coordinator
{scope}
The offline `GUIDE.html` in the `{slug}` skill folder explains this release's decision graph,
commands, intents and handoffs. It is documentation, not an activation mechanism.

This skill holds for the rest of the conversation. When a later request, or a part of a
larger task you are doing, is work this catalog covers (a follow-up that changes the
result, another screen, a review), invoke this skill again, or the {name} skill for that
work, and start from step 1 before you do it by hand: the invocation is what lets the
host run its launcher calls, and the user installed {name} so that the work of its
sources is done with them.

Speak to the user about the work: what each part of the plan makes or checks, in their
words, and the choices it leads to. Classification, plans, maps, steps, records and
launcher calls are this coordinator's mechanics: run them without announcing or
recapping them.

This file holds no method. What {name} knows about the work (the procedure, the criteria and the
checks of what it absorbs) comes back from the coordinator, with the step. Until you have a
step's instructions the work is done by hand, however small the task and however short the
file: size is no reason to skip the calls. A task for one capability takes two calls to reach its
instructions (the catalog, then your decision), with no map and no approval, and one to hand
its result over.

Use the `coordinate` tool of the `{plugin["slug"]}-coordinator` server for the actions below. Its
arguments, with `project` the absolute project directory in every call:

- read the catalog: `{{"action": "plan", "project": "<project>", "task": "<user task>"{tool_read}
- decide: `{{"action": "plan", "project": "<project>", "task": "<same task>", "payload": {{<decision>}}}}`,
  with `"confirm": true` when the user asked for the work to be done
- hand a step over: `{{"action": "step", "project": "<project>", "map_id": "<map_id>", "capability": "<step_id>",
  "payload": {{"outputs": {{"<name>": "<text>"}}, "checks": [{{"name": "<check>", "status": "pass", "evidence": "<what was run or observed>"}}]}}}}`
- hand over the result of a `direct` answer: `{{"action": "record", "project": "<project>", "direct": true,
  "capability": "<capability>", "payload": {{"<name>": "<text>"}}}}`
- `resume` takes nothing more; `complete` takes `map_id`; `check` takes `map_id`, `capability` and the check
  objects as `payload`. The options of the launcher examples have the same names: `new`, `amend`, `brief`
  and `verify_files` are true or false, `stack` and `preserve_completed` are arrays like `focus`.

`payload` is the JSON object itself, never its text, and every output value is text. An answer
carries the arguments of the call that follows it (`submit_arguments`, and at the end
`submit_check_arguments` and `submit_complete_arguments`): send them with your values in place of the `<…>`
marks. The launcher examples below describe the same calls and are the fallback where the tool is
unavailable. Use its inline JSON flags with the host's argument escaping, or stdin. If the shell
requires a file, use a unique OS temporary file outside the project, pass it with the matching
file flag, and remove it in a finally block or shell trap even if the command fails.
The runtime returns its user-local `state_dir` for resumable work.

{choose}   `python {launcher} plan --compact {view} --task "<user task>" --project "<current project>"`.{fallback}
2. The result is `classification-required` with `context` and a compact `catalog`
   (empty fields are omitted). Entries marked `brief` index the capabilities
   outside the focus: a group of capability ids with what the group is for, or one
   capability with its role and intents. They belong to this same catalog. When any
   part of the task needs one, rerun the same command with `--focus <ids>`
   (capability ids or skill names, comma-separated, keeping the ones already in focus) to read its intents,
   exclusions, tools and constraints, then select it: the plan covers the whole
   request, not only the capabilities in focus. A capability in focus through a skill's
   name lists its tools by name; what it uses each for comes with its step, and before
   that when `--focus` names the capability itself. `needs_to_judge`, when present, names
   the capabilities whose selection carries a `needs` judgment for each prerequisite
   listed, also for one that does not apply. YOU are the AI classifier: apply the Classification
   rules at the end of this file to the task and the project. Interpret outcomes,
   negations and constraints; never use keyword matching or ask the user to classify skills.
   Check required tools and hook policies for selected capabilities and prerequisites
   against this host's actual integrations and permissions; never auto-register hooks.
   Pass the decision as the plan payload, copying context.task, context.stack_tokens and
   context.catalog_digest exactly. Reuse the same stack options (for example `--stack stack:css-only`). CLI equivalent:
   `python {launcher} plan --task "<same task>" --project "<current project>" --classification-json <decision-json>`.
   When the user asked for the work to be done, not proposed, add `--confirm` to that
   same call: the plan needs no further approval, and the result is its first step.
   A `no_match` or `needs_clarification` result stops execution; explain or ask its
   questions. Never silently substitute a coordinator or another variant.
3. If `direct`, apply only its instructions and run its checks, then hand its
   `required_outputs` over before answering. Use record with direct=true, the capability,
   and its outputs as payload (CLI: `record --direct --capability <capability> --outputs-json <json>`).
   If `confirm` (the call had no `--confirm`), show the ordered plan in the user's words
   (what each step produces) and obtain one-line approval, then repeat the same plan
   call with `--confirm`. Use `resume` for an existing map; `--new` archives evidence
   when confirming a freshly classified task (add `--preserve-completed <steps>` to
   keep valid upstream outputs). A `confirm` result with `approval: not-needed` is one
   long step that gets a map so it can be resumed: repeat with `--confirm` without asking.
   When the user refines a request that has an active map, classify the refined request
   and repeat the plan call with `--amend`. This redoes every step by default. Inspect
   the previous map's task, classification, outputs and checks in
   `<state_dir>/state.json` before deciding what to reuse; `resume` also
   returns recorded outputs for the active step. If validity is unclear, redo the work.
   Judge which completed outputs still satisfy the refined request, then explicitly add
   `--preserve-completed <step IDs>` only for those steps and their unchanged upstream
   inputs. Never preserve work the user asked to change, or a step whose intent changed.
   The runtime rejects incompatible catalog, intent, stack and dependency bindings;
   matching IDs alone do not establish that the old work answers the new request.
   Read only the returned active capability body.
4. Perform the returned step using the host's tools. Do not load other capabilities.
   Replace `<package_root>` and `<state_dir>` in its instructions with the returned
   `package_root` and `state_dir`, and read prior outputs from `recorded_outputs`;
   helper paths never resolve against the user's project. Where the instructions point
   to a packaged original, open the named part when the task needs it, not everything first. Give the step what is
   already in the conversation (a brief, answers, approvals): do not ask for it again.
{install_block}
   Run a step in an isolated agent (Claude Code Agent, Codex `spawn_agent` with
   `fork_turns: "none"`, OpenCode `subagent`, Hermes `delegate_task`, Antigravity
   `invoke_subagent`) only when it
   asks the user nothing; a step that asks for approval or missing material runs in
   the main session. Pi executes every step sequentially in the main session.
5. A mapped step covers one capability. Its result names the `remaining_steps` and gives
   the exact launcher arguments in `submit`. Do not start the work of a later step before
   this one is submitted, even when the user approved the whole plan. Pass
   `{{"outputs": {{...}}, "checks": [...]}}` as the step payload using the bindings in
   `submit`; the result is the next step, until `checks`. Record only the checks the step's
   result lists in `checks`: those of the intent chosen for this step. The body's `## Checks`
   describes every check of the capability; one outside that list belongs to another intent
   or step and is rejected. That is:
   `python {launcher} step --project "<current project>" --map-id <map_id> --capability <step_id_or_capability> --step-json <json>`
   (outputs alone: `record --project "<current project>" --map-id <map_id> --capability <capability> --outputs-json <json>`).
   Never edit `<state_dir>/map.md` or `<state_dir>/state.json` yourself, invent outputs or
   overwrite earlier ones. A stale map or wrong-step error means the evidence belongs
   to other work: stop and report it; never resubmit it under another binding.
6. At completion (`checks`) run the returned `## Checks` with real tools; `submit_check` and
   `submit_complete` give the exact arguments. Checks not sent inside
   `step` go, as one object or an array, to
   `check --project "<current project>" --map-id <map_id> --capability <owner> --result-json <json>`,
   taking the owner from `checks_by_capability`; then close the map with
   `complete --project "<current project>" --map-id <map_id>`. Each check object is
   {{"name": "<check>", "status": "pass|fail|not-tested|not-applicable", "evidence": "<command/output or observation>"}}.
   `not-tested`: the check applies but could not be run; say why. `not-applicable`: only for a
   check in `check_conditions` whose condition does not hold for this task; the evidence says why.
   Static checklists are not evidence of passing. Do not modify source plugins.
{_embedded_rules(classify_prompt)}'''


def _install_steps(host: str, plugin: dict, reviews_hooks: bool) -> str:
    """The host's own install command for this adapter folder, and what is active after it.

    Each command was run on the real host before it was written here; Hermes was not, so it gets none.
    """
    slug, here = plugin["slug"], "<path of this folder>"
    active = "Everything this release declares is active"
    if host == "claude-code":
        steps = (f"```sh\nclaude plugin marketplace add {here}\nclaude plugin install {slug}@{slug}\n```\n\n"
                 f"For one session only: `claude --plugin-dir {here}`. {active} as soon as the plugin is enabled: "
                 "there is no further step.")
    elif host == "codex":
        steps = f"```sh\ncodex plugin marketplace add {here}\ncodex plugin add {slug}@{slug}\n```\n\n"
        steps += ("Then open `/hooks` in Codex, trust this plugin's hooks and start a new thread. Codex skips every "
                  "plugin's hooks until its user reviews them, and asks again when a release changes them, so what "
                  "this release declares is not active on Codex until that review. No package can skip it."
                  if reviews_hooks else "The skills are available from the next thread.")
    elif host == "pi":
        steps = (f"```sh\npi install {here}\n```\n\nAdd `-l` to install for the current project only. "
                 f"{active} from the next run: there is no further step.")
    elif host == "antigravity":
        steps = (f"```sh\nagy plugin install {here}\n```\n\n"
                 "Antigravity IDE shares `~/.gemini/config` with `agy`, so plugins installed here are available to "
                 f"both. {active} from the next session: there is no further step.")
    elif host == "vscode-copilot":
        steps = (f"Copy the skill folders from `{here}/skills/` into `~/.copilot/skills/` (user-wide) or "
                 "`.github/skills/` (workspace). Copy `instructions/*.instructions.md` into VS Code's user `prompts/` "
                 "folder (`%APPDATA%/Code/User/prompts` on Windows, `~/Library/Application Support/Code/User/prompts` "
                 "on macOS, `~/.config/Code/User/prompts` on Linux) or `.github/instructions/`. If `mcp.json` is "
                 "present, merge its `servers` entries into VS Code's user `mcp.json` (replacing `<path of this "
                 f"folder>` with the adapter path). {active} from the next Copilot Chat session.")
    elif host == "opencode":
        steps = ("Add this folder to `plugins` in `opencode.json` (`~/.config/opencode/opencode.json`, or the "
                 f"project's own), as a `file:///` URL:\n\n```json\n{{\"plugins\": [\"file:///{here}\"]}}\n```\n\n"
                 f"{active} from the next session: there is no further step.")
    else:
        return ""
    return f"\n\n## Install\n\n{steps}"


def copy_as_lf(source: str, target: str) -> str:
    """A file of the factory into a build, with LF whatever the checkout of Muro has (Git's `core.autocrlf`)."""
    data = Path(source).read_bytes()
    Path(target).write_bytes(data if b"\0" in data else data.replace(b"\r\n", b"\n"))
    shutil.copystat(source, target)
    return target


def _check_coordinator_protocol(runtime: Path) -> None:
    """Read the override's ABI declaration without importing code from a package."""
    entrypoint = runtime / "runtime.py"
    required = (entrypoint, runtime / "coordinator_server.py", runtime / "state_location.py")
    if all(path.is_file() for path in required):
        declarations = ast.parse(entrypoint.read_text(encoding="utf-8"), filename=str(entrypoint)).body
        for node in declarations:
            if isinstance(node, ast.Assign) and isinstance(node.value, ast.Constant):
                if (any(isinstance(t, ast.Name) and t.id == "COORDINATOR_PROTOCOL" for t in node.targets)
                        and type(node.value.value) is int and node.value.value == COORDINATOR_PROTOCOL):
                    return
    raise ValueError(f"{runtime} must support coordinator protocol {COORDINATOR_PROTOCOL}. "
                     "Update the package runtime or use the factory runtime.")


def write_adapters(dist: Path, plugin: dict, package_source: Path, capabilities: list | None = None,
                   entries: list[dict] | None = None, delivery: dict | None = None) -> None:
    """Write documented skill layouts and independently runnable host launchers."""
    shutil.copytree(package_source, dist / "muro", ignore=shutil.ignore_patterns("__pycache__", "*.pyc"),
                    copy_function=copy_as_lf)
    (dist / "muro.py").write_text(_LAUNCHER, encoding="utf-8", newline="\n")
    plugin_doc = {
        "name": plugin["slug"], "displayName": plugin["name"],
        "version": plugin["version"],
        "description": f"{plugin['name']} — unified multi-host coordinator plugin",
        "author": {"name": "Muro contributors"},
    }
    (dist / ".claude-plugin").mkdir()
    (dist / ".claude-plugin" / "plugin.json").write_text(json.dumps(plugin_doc, indent=2), encoding="utf-8", newline="\n")
    if capabilities is None and (dist / "capabilities").is_dir():
        from .core import parse_capability
        capabilities = [parse_capability(p) for p in sorted((dist / "capabilities").glob("*.md"))]
    classify_file = dist / "prompts" / "classify.md"
    classify_prompt = classify_file.read_text(encoding="utf-8") if classify_file.is_file() else None
    coordinator_name = plugin["slug"] + "-coordinator"
    host_delivery = delivery
    if capabilities:
        existing = mcp_servers(delivery)
        _check_coordinator_protocol(dist / "muro")
        if coordinator_name in {server["name"] for server in existing} or (
                (package_server(delivery) or {}).get("name") == coordinator_name):
            raise ValueError(f"Coordinator server name already declared: {coordinator_name}")
        coordinator = {"name": coordinator_name, "run": ["python", "<package_root>/muro.py", "coordinator-server"]}
        host_delivery = {**(delivery or {}), "mcp_servers": [*existing, coordinator]}
    for host in ("claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "vscode-copilot"):
        root = dist / "adapters" / host
        skill_dir = root / "skills" / plugin["command"]
        skill_dir.mkdir(parents=True)
        # The Muro system section, then the declared session text: every release injects the first by itself
        # (owner, 2026-11-27; ADR-0037), the second only when delivery.json declares it (ADR-0016).
        policy = injected_text(session_text(delivery), plugin, capabilities or [], entries)
        reminder = turn_reminder(plugin, capabilities or [], entries)
        opt_in_reminder = (plugin.get("turn_reminder") is True) and bool(capabilities)
        if policy:
            (root / "policy.md").write_text(policy, encoding="utf-8", newline="")
        if capabilities:
            (skill_dir / "SKILL.md").write_text(
                _skill(plugin, host, capabilities=capabilities, classify_prompt=classify_prompt, entries=entries),
                encoding="utf-8", newline="\n")
        (skill_dir / "muro.py").write_text(_LAUNCHER, encoding="utf-8", newline="\n")
        # A skill directory is independently installable; omit build-only graph bundle inside runtime muro/.
        shutil.copytree(
            dist / "muro",
            skill_dir / "muro",
            ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "cytoscape.min.js", "guide.html"),
        )
        shutil.copy2(dist / "ROUTER.md", skill_dir / "ROUTER.md")
        shutil.copytree(dist / "capabilities", skill_dir / "capabilities")
        shutil.copytree(dist / "prompts", skill_dir / "prompts")
        shutil.copytree(dist / "LICENSES", skill_dir / "LICENSES")
        shutil.copy2(dist / "NOTICE.md", skill_dir / "NOTICE.md")
        shutil.copy2(dist / "sources.json", skill_dir / "sources.json")
        shutil.copy2(dist / "GUIDE.html", skill_dir / "GUIDE.html")
        shutil.copy2(dist / "guide-examples.json", skill_dir / "guide-examples.json")
        if (dist / DELIVERY_FILE).is_file():
            shutil.copy2(dist / DELIVERY_FILE, skill_dir / DELIVERY_FILE)
        if (dist / PACKAGE_SERVER_FILE).is_file():
            shutil.copy2(dist / PACKAGE_SERVER_FILE, skill_dir / PACKAGE_SERVER_FILE)
        if (dist / CUSTOM_RECEIPT).is_file():
            shutil.copy2(dist / CUSTOM_RECEIPT, skill_dir / CUSTOM_RECEIPT)
        if (dist / CUSTOM_DIRECTORY).is_dir():
            shutil.copytree(dist / CUSTOM_DIRECTORY, skill_dir / CUSTOM_DIRECTORY)
        if (dist / ENTRIES_FILE).is_file():        # the runtime indexes a focused view by entry
            shutil.copy2(dist / ENTRIES_FILE, skill_dir / ENTRIES_FILE)
        if (dist / "scripts").is_dir():
            shutil.copytree(dist / "scripts", skill_dir / "scripts")
        entry_names = []
        for entry in entries or []:
            entry_dir = root / "skills" / entry["name"]
            entry_dir.mkdir()
            (entry_dir / "SKILL.md").write_text(
                _skill(plugin, host, capabilities=capabilities, classify_prompt=classify_prompt, entry=entry,
                       entries=entries),
                encoding="utf-8", newline="\n")
            entry_names.append(entry["name"])
        commands = declared_commands(delivery)
        if host in COMMAND_SKILL_HOSTS:
            _write_command_skills(root, plugin, host, commands)
        replaces = [r for r in plugin.get("replaces", []) if isinstance(r, str) and r.strip()]
        replaces_note = ""
        if replaces:
            replaces_note = ("\n\nThis package absorbs these skills or plugins: " + ", ".join(f"`{r}`" for r in replaces)
                             + ". If any is installed on this host, switch it off: hosts pick a skill by its "
                             "description, and an installed original competes with this coordinator for the same requests.")
        entries_note = ""
        if entry_names:
            listed = ", ".join(f"`skills/{n}`" for n in entry_names)
            entries_note = (f"Install the discovery entries {listed} beside it, in the same skills folder: each holds "
                            f"only a SKILL.md that runs the runtime of `skills/{plugin['command']}`. ")
        coordinator_note = (" Install the hermes-mcp companion for the coordinator tool, or use the skill launcher."
                            if capabilities and host == "hermes" else "")
        (root / "INSTALL.md").write_text(
            f"# {plugin['name']} on {host}\n\n"
            "Install this complete adapter directory as the host's native plugin/package, including its manifest and entrypoint. "
            f"`skills/{plugin['command']}` holds the standalone runtime, catalog, license notices and offline `GUIDE.html`. "
            f"{entries_note}"
            f"Open `skills/{plugin['command']}/GUIDE.html` for this release's illustrated decision graph and commands. "
            "The universal fallback is `python muro.py` inside that folder. "
            f"See README.md in the source project for current verification limits.{replaces_note}"
            f"{coordinator_note}"
            f"{install_note(delivery, host, plugin['command'], policy)}"
            f"{command_note(delivery, host, plugin)}"
            f"{_install_steps(host, plugin, host == 'codex' and bool(codex_hooks(delivery, plugin['command'], plugin['name'], bool(policy))))}\n",
            encoding="utf-8", newline="\n")
        if host == "claude-code":
            (root / ".claude-plugin").mkdir()
            (root / ".claude-plugin" / "plugin.json").write_text(json.dumps(plugin_doc, indent=2), encoding="utf-8", newline="\n")
            # The adapter folder is its own marketplace, so the host's install command accepts it as it is.
            marketplace = {"name": plugin["slug"], "owner": plugin_doc["author"],
                           "metadata": {"description": f"{plugin['name']}, installed from this folder"},
                           "plugins": [{"name": plugin["slug"], "source": "./",
                                        "description": plugin_doc["description"], "version": plugin["version"]}]}
            (root / MARKETPLACE_FILES[host]).write_text(json.dumps(marketplace, indent=2), encoding="utf-8", newline="\n")
            # Installing the plugin is the consent: what delivery.json declares is registered when it is enabled.
            registered = claude_code_hooks(delivery, plugin["command"], plugin["name"], turn_reminder=opt_in_reminder)
            module = write_claude_policy(root, plugin)
            if module:
                registered = registered or {}
                registered["modules"] = [module]
            if registered:
                (root / "hooks").mkdir(exist_ok=True)
                (root / "hooks" / "hooks.json").write_text(json.dumps(registered, indent=2), encoding="utf-8", newline="\n")
            servers = claude_code_mcp(host_delivery, plugin["command"])
            if servers:
                (root / ".mcp.json").write_text(json.dumps(servers, indent=2), encoding="utf-8", newline="\n")
        elif host == "codex":
            # Both modern and compatibility entrypoints refer to the same packaged resources.
            portable = {"$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
                        "name": plugin["slug"], "version": plugin["version"],
                        "description": plugin_doc["description"]}
            (root / "plugin.json").write_text(json.dumps(portable, indent=2), encoding="utf-8", newline="\n")
            (root / ".codex-plugin").mkdir()
            compatibility = {"name": plugin["slug"], "version": plugin["version"],
                             "description": plugin_doc["description"], "skills": "./skills/"}
            (root / ".codex-plugin/plugin.json").write_text(json.dumps(compatibility, indent=2), encoding="utf-8", newline="\n")
            # The adapter folder is its own marketplace, so `codex plugin marketplace add` accepts it as it is.
            marketplace = {"name": plugin["slug"], "interface": {"displayName": plugin["name"]},
                           "plugins": [{"name": plugin["slug"], "source": {"source": "local", "path": "./"},
                                        "policy": {"installation": "AVAILABLE", "authentication": "ON_INSTALL"},
                                        "category": "Productivity"}]}
            (root / MARKETPLACE_FILES[host]).parent.mkdir(parents=True)
            (root / MARKETPLACE_FILES[host]).write_text(json.dumps(marketplace, indent=2), encoding="utf-8", newline="\n")
            registered = codex_hooks(delivery, plugin["command"], plugin["name"], bool(policy))
            if registered:
                (root / "hooks").mkdir()
                (root / "hooks/hooks.json").write_text(json.dumps(registered, indent=2), encoding="utf-8", newline="\n")
            # Beside the root Agent Plugins manifest written above, which is where Codex looks for it.
            servers = agent_plugins_mcp(host_delivery, f"${{PLUGIN_ROOT}}/skills/{plugin['command']}")
            if servers:
                (root / "mcp.json").write_text(json.dumps(servers, indent=2), encoding="utf-8", newline="\n")
        elif host == "pi":
            write_pi_adapter(root, plugin, bool(policy), placeholder_launches(host_delivery), reminder=reminder,
                             prompts={command["name"]: command_file(plugin, command, host) for command in commands})
        elif host == "opencode":
            write_opencode_adapter(root, plugin, bool(policy), placeholder_launches(host_delivery), reminder=reminder,
                                   commands=[{"name": command["name"], "description": command["description"],
                                              "text": command_body(plugin, command, host)} for command in commands])
        elif host == "hermes":
            write_hermes_adapter(root, plugin, bool(policy), reminder=reminder)
            servers = agent_plugins_mcp(host_delivery, "${PLUGIN_ROOT}")
            if servers:
                write_hermes_servers(dist / "adapters" / "hermes-mcp", plugin, servers, dist,
                                     {server["source"] for server in mcp_servers(delivery)})
                if capabilities:
                    shutil.copytree(skill_dir, dist / "adapters" / "hermes-mcp", dirs_exist_ok=True)
        elif host == "antigravity":
            write_antigravity_adapter(root, plugin, policy, antigravity_mcp(host_delivery, plugin["command"]),
                                      antigravity_hooks(delivery, plugin["command"], turn_reminder=opt_in_reminder))
        elif host == "vscode-copilot":
            write_vscode_copilot_adapter(root, plugin, policy, vscode_copilot_mcp(host_delivery, plugin["command"]))


def _repository_source(source, adapter: PurePosixPath):
    """A marketplace entry's local source, relative to its adapter folder, made relative to the repository."""
    if isinstance(source, dict) and source.get("source") == "local" and isinstance(source.get("path"), str):
        return {**source, "path": _repository_source(source["path"], adapter)}
    if isinstance(source, str) and source.startswith("."):
        return f"./{(adapter / source).as_posix()}"
    raise ValueError(f"{adapter}: a plugin source a Muro build does not write: {source!r}")


def write_repository_marketplaces(repository: Path, folder: str) -> list[Path]:
    """Write, at the root of `repository`, the marketplace of each host that has one, for the release
    published in its subfolder `folder`: the adapter's own marketplace, with each plugin's source moved
    to the adapter folder. A host, and Muro's desktop app, then find the plugin from the repository's
    address. Every file is read before any is written: a folder without a release writes nothing."""
    relative = Path(folder)
    if not folder or relative.anchor or any(part in (".", "..") for part in relative.parts):
        raise ValueError(f"{folder!r} is not a folder inside the repository")
    documents = {}
    for host, name in MARKETPLACE_FILES.items():
        adapter = PurePosixPath(*relative.parts, "adapters", host)
        source = repository / adapter.as_posix() / name
        if not source.is_file():
            raise ValueError(f"{source} is missing: {folder} holds no {host} adapter of a built release")
        document = json.loads(source.read_text(encoding="utf-8"))
        document["plugins"] = [{**entry, "source": _repository_source(entry.get("source"), adapter)}
                               for entry in document.get("plugins") or []]
        documents[repository / name] = document
    for path, document in documents.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(document, indent=2), encoding="utf-8", newline="\n")
    return list(documents)
