"""Commands the user types: a delivery form the harmonizing AI declares (owner, 2026-12-05, ADR-0044).

"oggi muro non sa generare comandi, ma dovrebbe". The AI decides which commands a package offers, starting
from the commands its sources ship; Python checks shape and names and writes each host's native form of a
command the user types and the model is not offered. Running one hands its request to the package's own
skill, focused on its capabilities: the same coordinator classifies and runs the work. The host evidence is
in docs/verification/2026-12-05-host-command-forms.md.
"""
import copy
import json
import shutil
import subprocess

import pytest

from muro import build_release
from muro.cli import main
from muro.commands import name_errors as command_name_errors
from muro.delivery import validate_delivery
from muro.routing import catalog_digest
from routing_helpers import copy_fixture

PLUGIN = {"slug": "muro", "name": "Muro", "command": "muro", "version": "0.1.0"}
TASK = "Check the current draft against the house rules and report what breaks them."


class Cap:
    def __init__(self, identifier):
        self.id = identifier
        self.hooks = []


def command(**over):
    base = {"name": "muro-check", "description": "Check a draft against the house rules.", "task": TASK,
            "capabilities": ["x"], "reason": "The source shipped /check and its users type it daily.",
            "argument_hint": "[file or section]"}
    base.update(over)
    return base


def doc(*commands, decisions=None):
    document = {"decisions": decisions or [
        {"source": "demo", "content": "The whole skill.", "form": "capability", "targets": ["x"],
         "reason": "One task-specific procedure."}]}
    if commands:
        document["commands"] = list(commands)
    return document


def errors_for(document, capabilities=("x",)):
    return validate_delivery(document, [Cap(c) for c in capabilities], {"demo"})


def test_a_declared_command_with_every_field_is_valid():
    assert errors_for(doc(command())) == []
    without_hint = command()
    del without_hint["argument_hint"]
    assert errors_for(doc(without_hint)) == []


@pytest.mark.parametrize("broken, message", [
    ({"task": ""}, "task"),
    ({"reason": " "}, "reason"),
    ({"description": "Two\nlines."}, "description"),
    ({"description": "x" * 1025}, "1024"),
    ({"capabilities": []}, "capabilities"),
    ({"capabilities": ["ghost"]}, "unknown capability ghost"),
    ({"capabilities": ["x", "x"]}, "duplicate capability"),
    ({"argument_hint": "a\nb"}, "argument_hint"),
    ({"argument_hint": "x" * 81}, "argument_hint"),
    ({"when": "keyword"}, "exactly"),
    ({"name": ["muro-check"]}, "name must be nonempty text"),
    ({"capabilities": [{"a": 1}]}, "capabilities must be a nonempty list"),
    ({"description": "One two."}, "description must be one nonempty line"),
    ({"argument_hint": "a\rb"}, "argument_hint"),
    ({"task": "Flag every invoice above $5 and pay $1."}, "a host rewrites"),
    ({"description": "Check $ARGUMENTS now."}, "a host rewrites"),
    ({"task": "Check ${draft}."}, "a host rewrites"),
    ({"task": "Run !`ls` first."}, "a host rewrites"),
], ids=["empty-task", "empty-reason", "two-line-description", "long-description", "no-capability",
        "unknown-capability", "duplicate-capability", "two-line-hint", "long-hint", "extra-key", "list-name",
        "dict-capability", "line-separator", "carriage-return-hint", "dollar-digit", "arguments", "dollar-brace",
        "shell-line"])
def test_command_shapes_are_checked(broken, message):
    errors = errors_for(doc(command(**broken)))
    assert any(message in error for error in errors), errors


def test_commands_must_be_a_nonempty_array_of_unique_names():
    assert any("commands" in e for e in errors_for({**doc(), "commands": []}))
    assert any("commands" in e for e in errors_for({**doc(), "commands": {"muro-check": {}}}))
    assert any("duplicate command" in e for e in errors_for(doc(command(), command())))


def test_a_command_decision_names_the_capabilities_a_declared_command_starts():
    covered = doc(command(), decisions=[
        {"source": "demo", "content": "skills/**", "form": "capability", "targets": ["x", "y"], "reason": "R."},
        {"source": "demo", "content": "commands/check.md (/check)", "form": "command", "targets": ["x"], "reason": "R."}])
    assert errors_for(covered, ("x", "y")) == []
    uncovered = copy.deepcopy(covered)
    uncovered["decisions"][1]["targets"] = ["y"]
    assert any("no one declared command starts all of them" in e for e in errors_for(uncovered, ("x", "y")))
    empty = copy.deepcopy(covered)
    empty["decisions"][1]["targets"] = []
    assert any("form command needs at least one target" in e for e in errors_for(empty, ("x", "y")))
    alone = doc(decisions=covered["decisions"])
    assert any("no one declared command starts all of them" in e for e in errors_for(alone, ("x", "y")))


def test_one_command_starts_all_the_targets_of_a_command_decision():
    # Two commands that start x and y between them do not carry one source command whose work is x and y.
    split = doc(command(name="muro-x", capabilities=["x"]), command(name="muro-y", capabilities=["y"]), decisions=[
        {"source": "demo", "content": "skills/**", "form": "capability", "targets": ["x", "y"], "reason": "R."},
        {"source": "demo", "content": "commands/check.md (/check)", "form": "command", "targets": ["x", "y"],
         "reason": "R."}])
    errors = errors_for(split, ("x", "y"))
    assert any("command decision of demo targets x, y" in e for e in errors), errors
    whole = copy.deepcopy(split)
    whole["commands"][0]["capabilities"] = ["x", "y"]
    assert errors_for(whole, ("x", "y")) == []


@pytest.mark.parametrize("name, entries, message", [
    ("Muro-Check", None, "kebab-case"),
    ("check", None, "start with 'muro-'"),
    ("muro-stories", {"entries": [{"name": "muro-stories", "description": "Use when x.", "capabilities": ["x"]}]},
     "entry"),
])
def test_command_names_cannot_collide_with_other_skills(name, entries, message):
    errors = command_name_errors(doc(command(name=name)), PLUGIN, entries)
    assert any(message in error for error in errors), errors
    assert command_name_errors(doc(command()), PLUGIN, entries) == []
    assert command_name_errors(doc(), PLUGIN, entries) == []
    assert command_name_errors(None, PLUGIN, entries) == []


def test_name_checks_leave_a_malformed_declaration_to_the_shape_checks():
    # `--validate` runs them beside `validate_delivery`, which reports these; they neither crash nor add noise.
    for document in ({"commands": "muro-check"}, {"commands": [7, {"name": ["muro-check"]}]}, ["a", "list"]):
        assert command_name_errors(document, PLUGIN, None) == []
    for entries in ({"entries": 5}, {"entries": [{"name": ["muro-check"]}, 7]}, ["a", "list"]):
        assert command_name_errors(doc(command()), PLUGIN, entries) == []


def test_validate_reports_malformed_entries_beside_commands_without_a_traceback(tmp_path, capsys):
    package = copy_fixture(tmp_path / "package")
    (package / "entries.json").write_text(json.dumps({"entries": 5}), encoding="utf-8")
    assert main(["validate", "--manifest", str(package / "sources.json")]) == 1
    captured = capsys.readouterr()
    assert "Traceback" not in captured.out + captured.err and "entries" in captured.out + captured.err


def test_validate_refuses_a_command_name_without_the_plugin_prefix(tmp_path, capsys):
    package = copy_fixture(tmp_path / "package")
    path = package / "delivery.json"
    document = json.loads(path.read_text(encoding="utf-8"))
    document["commands"][0]["name"] = "check"
    path.write_text(json.dumps(document, indent=2), encoding="utf-8")
    assert main(["validate", "--manifest", str(package / "sources.json")]) == 1
    captured = capsys.readouterr()
    assert "command name check must start with 'pressroom-'" in captured.out + captured.err


def test_changing_a_command_changes_the_catalog_digest():
    first, second = doc(command()), doc(command(task="Another request."))
    assert catalog_digest([], {}, "rules", first) != catalog_digest([], {}, "rules", second)


def release_with(project, tmp_path, *commands, entries=None):
    (project / "delivery.json").write_text(json.dumps(doc(*commands)), encoding="utf-8")
    if entries:
        (project / "entries.json").write_text(json.dumps(entries), encoding="utf-8")
    return build_release(project / "sources.json", project, tmp_path / "out")


def front_and_body(path):
    _, front, body = path.read_text(encoding="utf-8").split("---", 2)
    return front, body


def test_claude_code_gets_a_skill_the_user_types_and_the_model_is_not_offered(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    skill = release / "adapters" / "claude-code" / "skills" / "muro-check" / "SKILL.md"
    front, body = front_and_body(skill)
    assert "name: muro-check" in front
    assert "description: Check a draft against the house rules." in front
    assert "disable-model-invocation: true" in front
    assert 'argument-hint: "[file or section]"' in front.splitlines()   # quoted: bare, YAML reads a list
    assert "user-invocable" not in front
    # The body hands over to the package's own skill, focused on the command's capabilities.
    assert TASK in body and "$ARGUMENTS" in body
    assert "`muro` skill" in body and "--focus x" in body
    # The command turn pre-approves the launcher exactly as the umbrella skill it hands over to does.
    umbrella, _ = front_and_body(release / "adapters" / "claude-code" / "skills" / "muro" / "SKILL.md")
    allowed = [line for line in umbrella.splitlines() if line.startswith("allowed-tools:")]
    assert len(allowed) == 1 and allowed[0] in front.splitlines()
    install = (release / "adapters" / "claude-code" / "INSTALL.md").read_text(encoding="utf-8")
    assert "/muro:muro-check" in install and "Run live on Claude Code" in install


def test_codex_gets_an_explicit_skill_without_a_placeholder(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    folder = release / "adapters" / "codex" / "skills" / "muro-check"
    front, body = front_and_body(folder / "SKILL.md")
    assert "name: muro-check" in front
    assert TASK in body and "--focus x" in body
    assert "$ARGUMENTS" not in body          # Codex keeps the user's words as their own message
    policy = (folder / "agents" / "openai.yaml").read_text(encoding="utf-8")
    assert "allow_implicit_invocation: false" in policy
    install = (release / "adapters" / "codex" / "INSTALL.md").read_text(encoding="utf-8")
    assert "$muro:muro-check" in install and "`/skills`" in install and "not offered" in install
    assert "not run live" in install
    assert "allowed-tools" not in front and "disable-model-invocation" not in front


def test_vscode_copilot_gets_a_user_only_skill_without_a_placeholder(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    front, body = front_and_body(release / "adapters" / "vscode-copilot" / "skills" / "muro-check" / "SKILL.md")
    assert "disable-model-invocation: true" in front and "argument-hint:" in front
    assert TASK in body and "$ARGUMENTS" not in body
    install = (release / "adapters" / "vscode-copilot" / "INSTALL.md").read_text(encoding="utf-8")
    assert "/muro-check" in install and "not run live" in install


def test_pi_gets_a_prompt_template_its_manifest_lists(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    root = release / "adapters" / "pi"
    manifest = json.loads((root / "package.json").read_text(encoding="utf-8"))
    assert manifest["pi"]["prompts"] == ["./prompts"]
    front, body = front_and_body(root / "prompts" / "muro-check.md")
    assert "description: Check a draft against the house rules." in front and "argument-hint:" in front
    assert TASK in body and "$ARGUMENTS" in body and "--focus x" in body
    assert not (root / "skills" / "muro-check").exists()
    install = (root / "INSTALL.md").read_text(encoding="utf-8")
    assert "/muro-check" in install and "not run live" in install


def opencode_run(tmp_path, root, script):
    executable = shutil.which("node")
    if not executable:
        pytest.skip("Node is needed to execute the OpenCode package entrypoint")
    path = tmp_path / "opencode-boundary.mjs"
    path.write_text(script, encoding="utf-8")
    done = subprocess.run([executable, str(path), str(root)], cwd=tmp_path, capture_output=True, text=True,
                          encoding="utf-8")
    assert done.returncode == 0, done.stderr or done.stdout
    return json.loads(done.stdout)


OPENCODE_HOST = r'''
import { pathToFileURL } from 'node:url';
import path from 'node:path';
const root = process.argv[2];
const plugin = (await import(pathToFileURL(path.join(root, 'index.js')).href)).default;
const added = [], prompts = [], warnings = [];
console.warn = (...args) => warnings.push(args.join(' '));
const noop = async () => {};
const ctx = {
  session: {hook: noop, prompt: async (request) => { prompts.push(request); }},
  mcp: {transform: noop}, skill: {transform: async (fn) => fn({add: () => {}})},
  WITH_COMMAND
};
await plugin.setup(ctx);
for (const [index, text] of ['chapter 3', ''].entries()) {
  for (const entry of added) {
    await entry.execute({sessionID: 's' + index, prompt: {text, agent: 'build'}, delivery: 'queue'});
  }
}
console.log(JSON.stringify({names: added.map(e => e.name), descriptions: added.map(e => e.description), prompts, warnings}));
'''


def test_opencode_registers_the_command_and_substitutes_the_words_typed(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    result = opencode_run(tmp_path, release / "adapters" / "opencode", OPENCODE_HOST.replace(
        "WITH_COMMAND", "command: {transform: async (fn) => fn({add: (entry) => { added.push(entry); }})},"))
    assert result["names"] == ["muro-check"]
    assert result["descriptions"] == ["Check a draft against the house rules."]
    first, empty = result["prompts"]
    assert first["sessionID"] == "s0" and first["delivery"] == "queue" and first["agent"] == "build"
    assert TASK in first["text"] and "chapter 3" in first["text"] and "$ARGUMENTS" not in first["text"]
    assert TASK in empty["text"] and "$ARGUMENTS" not in empty["text"]
    install = (release / "adapters" / "opencode" / "INSTALL.md").read_text(encoding="utf-8")
    assert "/muro-check" in install and "not run live" in install


def test_opencode_without_the_command_api_still_starts(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    result = opencode_run(tmp_path, release / "adapters" / "opencode", OPENCODE_HOST.replace("WITH_COMMAND", ""))
    assert result["names"] == [] and result["prompts"] == []
    assert any("no command API" in warning for warning in result["warnings"]), result["warnings"]


def test_opencode_starts_when_its_command_api_refuses_the_commands(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    result = opencode_run(tmp_path, release / "adapters" / "opencode", OPENCODE_HOST.replace(
        "WITH_COMMAND", "command: {transform: async () => { throw new Error('refused by host'); }},"))
    assert result["names"] == [] and result["prompts"] == []
    assert any("refused by host" in warning for warning in result["warnings"]), result["warnings"]


def test_typed_forms_name_the_plugin_and_the_body_names_its_skill(portable_project, tmp_path):
    # A slug and a command that differ: a host types the plugin's slug, and the body invokes the command's skill.
    path = portable_project / "sources.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["plugin"].update(slug="deskkit", name="Deskkit", command="desk")
    path.write_text(json.dumps(manifest), encoding="utf-8")
    release = release_with(portable_project, tmp_path, command(name="desk-check"))
    claude = release / "adapters" / "claude-code"
    front, body = front_and_body(claude / "skills" / "desk-check" / "SKILL.md")
    assert "`desk` skill" in body and "Deskkit" in body
    assert "${CLAUDE_PLUGIN_ROOT}/skills/desk/muro.py" in front
    assert "/deskkit:desk-check" in (claude / "INSTALL.md").read_text(encoding="utf-8")
    assert "$deskkit:desk-check" in (release / "adapters" / "codex" / "INSTALL.md").read_text(encoding="utf-8")


@pytest.mark.parametrize("host, reason", [("hermes", "runs Python"), ("antigravity", "undocumented")])
def test_hosts_without_a_verified_form_carry_no_command_and_say_why(portable_project, tmp_path, host, reason):
    release = release_with(portable_project, tmp_path, command())
    root = release / "adapters" / host
    assert not (root / "skills" / "muro-check").exists() and not (root / "prompts").exists()
    install = (root / "INSTALL.md").read_text(encoding="utf-8")
    assert "muro-check" in install and reason in install


def test_a_package_without_commands_writes_no_command_surface(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path)
    adapters = release / "adapters"
    for host in ("claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "vscode-copilot"):
        assert sorted(p.name for p in (adapters / host / "skills").iterdir()) == ["muro"]
        assert "**Commands.**" not in (adapters / host / "INSTALL.md").read_text(encoding="utf-8")
    assert "prompts" not in json.loads((adapters / "pi" / "package.json").read_text(encoding="utf-8"))["pi"]
    assert not (adapters / "pi" / "prompts").exists()
    assert "command.transform" not in (adapters / "opencode" / "index.js").read_text(encoding="utf-8")


def test_the_build_refuses_a_command_named_like_an_entry(portable_project, tmp_path):
    entries = {"entries": [{"name": "muro-check", "description": "Use when checking.", "capabilities": ["x"]}]}
    with pytest.raises(ValueError, match="Invalid commands"):
        release_with(portable_project, tmp_path, command(), entries=entries)
    assert not (tmp_path / "out" / "muro").exists()


def test_the_release_guide_lists_the_commands(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    guide = (release / "GUIDE.html").read_text(encoding="utf-8")
    assert "Commands the user types" in guide
    assert "muro-check [file or section]" in guide and TASK in guide
