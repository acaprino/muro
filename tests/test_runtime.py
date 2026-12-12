"""Executable coordinator workflow tests."""
import json
import shutil

import pytest

from muro.state_location import state_directory
from muro.runtime import Coordinator
from routing_helpers import FIXTURE, copy_delivery, copy_prompts, decision, declare_prerequisite, proposed


@pytest.fixture
def package(tmp_path):
    # Capabilities and router only, with no manifest: the copy keeps the default identity and its state
    # folder is `.muro`.
    root = tmp_path / "package"
    root.mkdir()
    shutil.copytree(FIXTURE / "capabilities", root / "capabilities")
    shutil.copy2(FIXTURE / "ROUTER.md", root / "ROUTER.md")
    copy_prompts(root)
    copy_delivery(root)
    return root


SCROLL_STORY = ["story-brief", "pacing-spec", "scroll-build-gsap"]
BRIEF_OUTPUTS = {"audience": "first-time beekeepers", "angle": "one hive, one year",
                 "outline": "spring, summer, autumn, winter", "voice": "plain, warm, exact"}


def test_scroll_task_proposes_ordered_steps_without_writing_map(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    result = proposed(coordinator, "Plan a story and build its scroll movement", SCROLL_STORY, {"stack:gsap"})
    assert result["mode"] == "confirm"
    assert result["plan"] == SCROLL_STORY
    assert "instructions" not in result
    assert not (state_directory(tmp_path / "consumer", "muro") / "map.md").exists()


def test_single_step_needs_no_map_or_confirmation(package, tmp_path):
    # A short step runs directly; a step the catalog declares resumable gets a map (ADR-0015).
    result = proposed(Coordinator(package, tmp_path / "consumer"), "Decide how long each reveal lasts", ["pacing-spec"])
    assert result["mode"] == "direct"
    assert result["capability"] == "pacing-spec"
    assert "# Pacing specification" in result["instructions"]


def test_confirm_then_record_advances_one_step_at_a_time(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    task = "Plan a story and build its scroll movement"
    plan = proposed(coordinator, task, SCROLL_STORY, {"stack:gsap"})["plan"]
    step = coordinator.confirm(task, plan)
    assert step["capability"] == "story-brief"
    assert "Pacing specification" not in step["instructions"]
    map_id = step["map_id"]
    with pytest.raises(ValueError, match="voice"):
        coordinator.record({"angle": "one hive, one year"}, map_id, "story-brief")
    nxt = coordinator.record(dict(BRIEF_OUTPUTS), map_id, "story-brief")
    assert nxt["capability"] == "pacing-spec"
    with pytest.raises(ValueError, match="already recorded"):
        coordinator.record({"angle": "two hives"}, map_id, "pacing-spec")
    nxt = coordinator.record({"pacing-plan": "scrub", "reduced-motion": "disable"}, map_id, "pacing-spec")
    assert nxt["capability"] == "scroll-build-gsap"
    final = coordinator.record({"scroll-patch": "src/Story.tsx", "scroll-verified": "pending"}, map_id, "scroll-build-gsap")
    assert final["mode"] == "checks"
    assert final["map_id"] == map_id
    assert list(final["checks_by_capability"]) == ["story-brief", "pacing-spec", "scroll-build-gsap"]
    assert final["results"] == []
    text = (state_directory(tmp_path / "consumer", "muro") / "map.md").read_text(encoding="utf-8")
    assert "## Plan" in text and "## Outputs" in text
    assert "scroll-build-gsap" in text


def test_existing_outputs_skip_prerequisites_on_resume(package, tmp_path):
    # The catalog has no prerequisite edges; declare fixture edges to test the mechanism.
    declare_prerequisite(package, "scroll-build-gsap", "pacing-spec")
    # An after prerequisite needs one check scope (ADR-0018): story-brief scopes two, series-concept one.
    declare_prerequisite(package, "pacing-spec", "series-concept")
    coordinator = Coordinator(package, tmp_path / "consumer")
    state = state_directory(tmp_path / "consumer", "muro") / "state.json"
    state.parent.mkdir(parents=True)
    task = "Plan a story and build its scroll movement"
    route = decision(coordinator, task, ["scroll-build-gsap"], {"stack:gsap"})
    state.write_text(json.dumps({"schema_version": 2, "map_id": "saved-map", "classification": route, "task": task,
                                "plan": ["series-concept", "pacing-spec", "scroll-build-gsap"],
                                "stack_tokens": ["stack:gsap"],
                                "outputs": {"pacing-plan": "done", "reduced-motion": "done"},
                                "results": []}), encoding="utf-8")
    result = coordinator.resume()
    assert result["capability"] == "scroll-build-gsap"
    assert result["map_id"] == "saved-map"


def test_record_check_requires_evidence(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    task = "Plan a story"
    proposal = proposed(coordinator, task, ["story-brief"])
    step = coordinator.confirm(task, proposal["plan"])
    with pytest.raises(ValueError, match="evidence"):
        coordinator.record_check({"name": "audience_named", "status": "pass"}, step["map_id"], step["capability"])


def test_forbidden_stack_is_not_silently_replaced(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    with pytest.raises(ValueError, match="[Ii]ncompatible"):
        proposed(coordinator, "Plan a story and build its scroll movement", ["scroll-build-gsap"], {"stack:forbidden"})


def test_scroll_request_with_stated_behavior_needs_no_pacing_or_brief_step(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    result = proposed(coordinator, "Pin the opening section and scrub its image scale with ScrollTrigger",
                      ["scroll-build-gsap"], {"stack:gsap"})
    assert result["mode"] == "direct"
    assert result["capability"] == "scroll-build-gsap"


@pytest.mark.parametrize("atomic", [False, True])
@pytest.mark.parametrize("status", ["pass", "not-tested"])
def test_completed_map_supersedes_direct_handoff(package, tmp_path, atomic, status):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct({**BRIEF_OUTPUTS, "angle": "old"}, "story-brief")
    co.record_direct({"claims_table": "other", "corrections": "none"}, "fact-check")
    task = "Refresh the brief and pace it"
    step = co.confirm(task, proposed(co, task, ["story-brief", "pacing-spec"])["plan"])
    mid = step["map_id"]
    for cap, values in [("story-brief", BRIEF_OUTPUTS), ("pacing-spec", {"pacing-plan": "slow", "reduced-motion": "off"})]:
        checks = [dict(name=name, status=status, evidence="fixture") for name in step["checks"]]
        if atomic:
            step = co.step_atomic({"outputs": values, "checks": checks}, mid, cap)
        else:
            step = co.record(values, mid, cap)
            co.record_check(checks, mid, cap)
        if cap == "story-brief":
            assert co.resume()["recorded_outputs"]["angle"] == BRIEF_OUTPUTS["angle"]
            assert co.native_inputs("pacing-spec")["mode"] == "active-map"
    if not atomic:
        step = co.complete(mid)
    assert step["mode"] == "completed"
    fresh = Coordinator(package, tmp_path / "consumer")
    saved = fresh.native_inputs("pacing-spec")["recorded_outputs"]
    assert saved == ({"angle": BRIEF_OUTPUTS["angle"], "outline": BRIEF_OUTPUTS["outline"]} if status == "pass" else {})
    assert fresh._direct_outputs()["claims_table"] == "other"
    fresh.record_direct({**BRIEF_OUTPUTS, "angle": "newer"}, "story-brief")
    fresh.complete(mid)
    assert fresh.native_inputs("pacing-spec")["recorded_outputs"]["angle"] == "newer"


def test_failed_completion_keeps_the_old_handoff_until_the_retry(package, tmp_path, monkeypatch):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct({**BRIEF_OUTPUTS, "angle": "old"}, "story-brief")
    task = "Refresh the brief"
    step = co.confirm(task, proposed(co, task, ["story-brief"])["plan"])
    mid = step["map_id"]
    payload = {"outputs": BRIEF_OUTPUTS, "checks": [
        dict(name=name, status="pass", evidence="fixture") for name in step["checks"]]}
    with monkeypatch.context() as patch:
        def fail(state):
            raise OSError("map write failed")
        patch.setattr(co, "_write_state", fail)
        with pytest.raises(OSError, match="map write failed"):
            co.step_atomic(payload, mid, "story-brief")
    assert co._direct_outputs()["angle"] == "old"
    assert co.native_inputs("pacing-spec")["mode"] == "active-map"
    assert co.step_atomic(payload, mid, "story-brief")["mode"] == "completed"
    assert co.native_inputs("pacing-spec")["recorded_outputs"]["angle"] == BRIEF_OUTPUTS["angle"]


def test_repeated_producers_do_not_promote_one_arbitrary_brief(package, tmp_path):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct({**BRIEF_OUTPUTS, "angle": "old"}, "story-brief")
    task = "Write two separate briefs"
    answer = decision(co, task, ["story-brief", "story-brief"])
    for index, selection in enumerate(answer["selections"], 1):
        selection["step_id"] = f"story-brief#{index}"
    step = co.confirm(task, co.propose(task, classification=answer)["plan"])
    for index in (1, 2):
        payload = {"outputs": {**BRIEF_OUTPUTS, "angle": f"angle {index}"}, "checks": [
            dict(name=name, status="pass", evidence="fixture") for name in step["checks"]]}
        step = co.step_atomic(payload, step["map_id"], step["step_id"])
    assert step["mode"] == "completed"
    assert co.native_inputs("pacing-spec")["recorded_outputs"] == {}


def test_saved_context_is_scoped_across_direct_and_mapped_work(package, tmp_path):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct(BRIEF_OUTPUTS, "story-brief")
    other = {"claims_table": "unrelated", "corrections": "none"}
    receipt = co.record_direct(other, "fact-check")
    assert receipt["recorded_outputs"] == other
    direct = proposed(co, "Pace the opening", ["pacing-spec"])
    expected = {key: BRIEF_OUTPUTS[key] for key in ["angle", "outline"]}
    assert direct["recorded_outputs"] == co.native_inputs("pacing-spec")["recorded_outputs"] == expected
    task = "Refresh the brief and pace it"
    step = co.confirm(task, proposed(co, task, ["story-brief", "pacing-spec"])["plan"])
    assert step["recorded_outputs"] == {}
    co.record(BRIEF_OUTPUTS, step["map_id"], "story-brief")
    assert co.resume()["recorded_outputs"] == BRIEF_OUTPUTS


def test_restricted_results_reach_only_explicit_readers_on_resume(package, tmp_path):
    path = package / "capabilities/story-brief.md"
    original = path.read_text(encoding="utf-8")
    before = Coordinator(package, tmp_path).digest
    path.write_text(original.replace("id: story-brief", "id: story-brief\nrestricted_handoff: true"), encoding="utf-8")
    co = Coordinator(package, tmp_path)
    assert co.digest != before
    task = "Make a brief then pace the opening"
    step = co.confirm(task, proposed(co, task, ["story-brief", "pacing-spec"])["plan"])
    co.record(BRIEF_OUTPUTS, step["map_id"], "story-brief")
    assert Coordinator(package, tmp_path).resume()["recorded_outputs"] == {
        "angle": BRIEF_OUTPUTS["angle"], "outline": BRIEF_OUTPUTS["outline"]}
    path.write_text(original.replace("id: story-brief", "id: story-brief\nrestricted_handoff: 1"), encoding="utf-8")
    with pytest.raises(ValueError, match="restricted_handoff"):
        Coordinator(package, tmp_path)


@pytest.mark.parametrize("empty", [{}, [], " { } ", "[\n ]"])
def test_empty_structured_output_is_refused_before_persistence(package, tmp_path, empty):
    co = Coordinator(package, tmp_path / "consumer")
    with pytest.raises(ValueError, match="nonempty"):
        co.record_direct(dict(BRIEF_OUTPUTS, angle=empty), "story-brief")
    assert co._direct_outputs() == {}
