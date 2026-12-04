"""Structured transport for the packaged coordinator. The CLI owns action semantics."""
import json
from pathlib import Path
import sys

from .mcp import serve_tools


ACTIONS = ("plan", "resume", "step", "record", "check", "complete", "unlock")
TEXT_FIELDS = ("task", "capability", "map_id", "token")
FLAGS = ("confirm", "new", "amend", "brief", "direct", "verify_files")
LIST_FIELDS = ("focus", "stack", "preserve_completed")
PAYLOAD = {"plan": "classification-json", "step": "step-json", "record": "outputs-json", "check": "result-json"}


def serve(package: Path) -> int:
    from .cli import _captured
    from .runtime import runtime_main

    if hasattr(sys.stdin, "reconfigure"):
        sys.stdin.reconfigure(encoding="utf-8")
    slug = json.loads((package / "sources.json").read_text(encoding="utf-8"))["plugin"]["slug"]
    name = "coordinate"
    properties = {
        "action": {"type": "string", "enum": list(ACTIONS)},
        "project": {"type": "string", "description": "Absolute project directory"},
        **{key: {"type": "string"} for key in TEXT_FIELDS},
        **{key: {"type": "boolean"} for key in FLAGS},
        **{key: {"type": "array", "items": {"type": "string"}} for key in LIST_FIELDS},
        "payload": {"description": "Decision for plan, outputs for record, step data for step, evidence for check",
                    "anyOf": [{"type": "object"}, {"type": "array", "items": {"type": "object"}}]},
    }
    definition = {"name": name, "description": f"Plan, advance or resume work with {slug}.",
                  "inputSchema": {"type": "object", "properties": properties, "required": ["action", "project"],
                                  "additionalProperties": False}}

    def dispatch(tool, arguments):
        if tool != name or not isinstance(arguments, dict) or set(arguments) - properties.keys():
            raise ValueError("Unknown coordinator tool or arguments")
        action = arguments.get("action")
        project = Path(arguments["project"])
        if action not in ACTIONS or not project.is_absolute() or not project.is_dir():
            raise ValueError("Expected a coordinator action and an absolute project directory")
        argv = [action, "--package", str(package), "--project", str(project), "--compact"]
        if action == "plan" and "focus" not in arguments and "brief" not in arguments:
            argv.append("--brief")
        for key in TEXT_FIELDS:
            if key in arguments:
                if not isinstance(arguments[key], str):
                    raise ValueError(f"{key} must be a string")
                argv.append("--" + key.replace("_", "-") + "=" + arguments[key])
        for key in FLAGS:
            if not isinstance(arguments.get(key, False), bool):
                raise ValueError(f"{key} must be boolean")
            if arguments.get(key):
                argv.append("--" + key.replace("_", "-"))
        for key in LIST_FIELDS:
            if key in arguments:
                values = arguments[key]
                if not isinstance(values, list) or not all(isinstance(value, str) for value in values):
                    raise ValueError(f"{key} must be a list of strings")
                if key == "stack":
                    argv.extend("--stack=" + value for value in values)
                else:
                    argv.append("--" + key.replace("_", "-") + "=" + ",".join(values))
        if "payload" in arguments:
            if action not in PAYLOAD or not isinstance(arguments["payload"], (dict, list)):
                raise ValueError(f"Invalid payload for {action}")
            argv.append("--" + PAYLOAD[action] + "=" + json.dumps(arguments["payload"]))
        return _captured(lambda: runtime_main(argv))

    return serve_tools(slug + "-coordinator", [definition], dispatch)
