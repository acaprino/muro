"""Exercise the same coordinator through a real stdio client and across generated adapters."""
import json
from pathlib import Path
import subprocess
import sys

import pytest

from muro import build_release
from muro.routing import STRUCTURED_HANDOFF, LEGACY_HANDOFF
from routing_helpers import response
from test_audit_host import packaged


def rpc(launcher, method, params):
    requests = [{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
                {"jsonrpc": "2.0", "id": 2, "method": method, "params": params}]
    done = subprocess.run([sys.executable, str(launcher), "coordinator-server"],
                          input="".join(json.dumps(item, ensure_ascii=False) + "\n" for item in requests),
                          capture_output=True, text=True, encoding="utf-8", timeout=30, check=True)
    hello, answer = [json.loads(line)["result"] for line in done.stdout.splitlines()]
    assert "tools" in hello["capabilities"]
    return answer


def call(launcher, project, action, **kwargs):
    answer = rpc(launcher, "tools/call", {"name": "coordinate", "arguments": {
        "project": str(project), "action": action, **kwargs}})
    assert not answer["isError"], answer
    return json.loads(answer["content"][0]["text"])


def test_mcp_cli_and_legacy_resume(tmp_path):
    package = packaged(tmp_path)
    launcher = package / "muro.py"
    project = tmp_path / "consumer"
    project.mkdir()
    task = "Préparer un récit et définir son rythme"
    catalog = call(launcher, project, "plan", task=task)
    assert catalog["context"]["task"] == task
    assert catalog["catalog"] == call(launcher, project, "plan", task=task, brief=True)["catalog"]
    assert list(project.iterdir()) == [] and not Path(catalog["state_dir"]).exists()
    decision = response(call(launcher, project, "plan", task=task, focus=["story-brief", "pacing-spec"]),
                        ["story-brief", "pacing-spec"])
    step = call(launcher, project, "plan", task=task, payload=decision, confirm=True)
    resumed = json.loads(subprocess.check_output([sys.executable, str(launcher), "resume", "--project", str(project)]))
    assert resumed["map_id"] == step["map_id"]
    assert list(project.iterdir()) == []
    state = Path(step["state_dir"])
    legacy = project / ".pressroom"
    state.rename(legacy)
    prompt = package / "prompts" / "classify.md"
    updated = prompt.read_text(encoding="utf-8")
    assert STRUCTURED_HANDOFF in updated
    prompt.write_text(updated.replace(STRUCTURED_HANDOFF, LEGACY_HANDOFF), encoding="utf-8")
    lock = legacy / ".write-lock"
    lock.write_text(json.dumps({"token": "old-writer"}), encoding="utf-8")
    rejected = rpc(launcher, "tools/call", {"name": "coordinate", "arguments": {
        "project": str(project), "action": "unlock", "token": "wrong-token"}})
    assert rejected["isError"] and "token mismatch" in rejected["content"][0]["text"].lower()
    assert lock.is_file() and not state.exists()
    assert call(launcher, project, "unlock", token="old-writer")["unlocked"]
    assert not lock.exists()
    assert call(launcher, project, "resume")["map_id"] == step["map_id"]
    assert (legacy / "state.json").exists() and (state / "state.json").exists()


def test_replacement_checkout_cannot_resume_previous_map(tmp_path):
    launcher = packaged(tmp_path) / "muro.py"
    project = tmp_path / "consumer"

    def clone(name):
        origin = tmp_path / name
        subprocess.run(["git", "init", "--bare", "--quiet", str(origin)], check=True)
        subprocess.run(["git", "clone", "--quiet", str(origin), str(project)], check=True)

    clone("first")
    task = "Draft a story and decide its pacing"
    focus = ["story-brief", "pacing-spec"]
    catalog = call(launcher, project, "plan", task=task, focus=focus)
    step = call(launcher, project, "plan", task=task, payload=response(catalog, focus), confirm=True)
    assert call(launcher, project, "resume")["map_id"] == step["map_id"]

    project.rename(tmp_path / "original-checkout")
    clone("second")
    assert call(launcher, project, "plan", task=task)["state_dir"] != step["state_dir"]
    answer = rpc(launcher, "tools/call", {"name": "coordinate", "arguments": {
        "project": str(project), "action": "resume"}})
    assert answer["isError"] and "No active map" in answer["content"][0]["text"]
    assert [p.name for p in project.iterdir()] == [".git"]


def test_old_package_runtime_refused_before_publishing(portable_project, tmp_path):
    (portable_project / "muro" / "runtime.py").write_text("def runtime_main(argv): return 1\n", encoding="utf-8")
    output = tmp_path / "out"
    with pytest.raises(ValueError, match="Update the package runtime"):
        build_release(portable_project / "sources.json", portable_project, output)
    assert not (output / "muro").exists()


def test_seven_adapter_transports(portable_project, tmp_path):
    (portable_project / "delivery.json").write_text(json.dumps({
        "decisions": [{"source": "demo", "content": "Verify artifacts", "form": "capability",
                       "targets": ["x"], "reason": "The input verifies an artifact."}],
        "package_server": None,
    }), encoding="utf-8")
    release = build_release(portable_project / "sources.json", portable_project, tmp_path / "out")
    project = tmp_path / "consumer"
    project.mkdir()
    registrations = {"claude-code": ".mcp.json", "codex": "mcp.json", "opencode": "index.js",
                     "pi": "extensions/mcp.js", "hermes-mcp": "mcp.json", "antigravity": "mcp_config.json",
                     "vscode-copilot": "mcp.json"}
    launchers = []
    for host, filename in registrations.items():
        adapter = release / "adapters" / host
        assert "muro-coordinator" in (adapter / filename).read_text(encoding="utf-8")
        launcher = adapter / ("muro.py" if host == "hermes-mcp" else "skills/muro/muro.py")
        launchers.append(launcher)
        assert rpc(launcher, "tools/list", {})["tools"][0]["name"] == "coordinate"
        assert call(launcher, project, "plan", task="Verify the artifact", brief=True)["mode"] == "classification-required"
    assert list(project.iterdir()) == []

    task = "Verify the artifact"
    catalog = call(launchers[0], project, "plan", task=task)
    direct = call(launchers[1], project, "plan", task=task, payload=response(catalog, ["x"]))
    assert direct["mode"] == "direct"
    stored = call(launchers[2], project, "record", capability="x", direct=True, payload={"x": "verified"})
    assert stored["recorded_outputs"]["x"] == "verified"
    for launcher in launchers[3:]:
        assert call(launcher, project, "plan", task=task, payload=response(catalog, ["x"]))["recorded_outputs"]["x"] == "verified"
    assert list(project.iterdir()) == []

    # A workspace install (e.g. VS Code Copilot) also runs without creating Python cache files.
    skill_dir = project / ".github" / "skills" / "muro"
    skill_dir.parent.mkdir(parents=True)
    launchers[-1].parent.rename(skill_dir)
    before = set(project.rglob("*"))
    assert call(skill_dir / "muro.py", project, "plan", task=task)["mode"] == "classification-required"
    assert set(project.rglob("*")) == before
