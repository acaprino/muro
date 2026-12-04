"""Location of a plugin's state across hosts using the same project."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import tempfile


def _checkout_identity(project: Path) -> str:
    # Keep the JS in-process reminders in native_policy.py on the same wire format.
    # Windows libuv and CPython expose different device numbers for the same volume.
    def file_id(path: Path) -> str:
        info = path.stat()
        if os.name == "nt":
            birth = getattr(info, "st_birthtime_ns", info.st_ctime_ns)
            return f"{info.st_ino & ((1 << 64) - 1)}:{birth}"
        return f"{info.st_dev}:{info.st_ino}"

    try:
        folder = file_id(project)
    except FileNotFoundError:
        return "missing"
    for parent in (project, *project.parents):
        marker = parent / ".git"
        if marker.is_dir():
            # A filesystem may recycle an inode after deletion. Clone URLs distinguish
            # unrelated remotes even in that case, without depending on the current HEAD.
            config = marker / "config"
            urls = re.findall(rb"^[ \t]*url[ \t]*=[^\r\n]*", config.read_bytes(), re.I | re.M) if config.is_file() else []
            origins = hashlib.sha256(b"\n".join(urls)).hexdigest()
            return f"{folder}:git:{file_id(marker)}:{origins}"
        if marker.is_file():
            return f"{folder}:gitfile:{file_id(marker)}:{hashlib.sha256(marker.read_bytes()).hexdigest()}"
    return folder


def state_directory(project: Path, slug: str) -> Path:
    if not isinstance(slug, str) or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", slug):
        raise ValueError(f"Invalid plugin slug: {slug}")
    root = os.environ.get("MURO_STATE_HOME")
    if not root:
        base = os.environ.get("LOCALAPPDATA" if os.name == "nt" else "XDG_STATE_HOME")
        root = str((Path(base) if base else Path.home() / ".local" / "state") / "muro")
    project = project.resolve()
    identity = str(project)
    if os.name == "nt":
        identity = identity.lower()
    key = hashlib.sha256((identity + "\0" + _checkout_identity(project)).encode("utf-8")).hexdigest()
    directory = Path(root) / "projects" / key / slug
    if not directory.is_absolute() or directory.resolve().is_relative_to(project):
        raise ValueError("Muro requires an absolute state directory outside the project (MURO_STATE_HOME)")
    return directory


def legacy_directory(project: Path, slug: str) -> Path:
    legacy = project / f".{slug}"
    if legacy.is_symlink() or legacy.resolve() != project.resolve() / legacy.name:
        raise ValueError(f"Legacy state directory is a link: {legacy}")
    return legacy


def import_legacy_state(project: Path, slug: str, target: Path) -> None:
    if target.exists():
        return
    legacy = project / f".{slug}"
    if not any((legacy / name).is_file() for name in ("state.json", "context-outputs.json")):
        return
    legacy = legacy_directory(project, slug)

    def generations():
        tracked = (legacy / name for name in ("state.json", "context-outputs.json"))
        return tuple(path.stat().st_mtime_ns if path.exists() else None for path in tracked)

    before = generations()

    def check_source(directory, names):
        for name in names:
            source = Path(directory) / name
            if name == ".write-lock":
                raise ValueError(f"Legacy state is locked in {legacy}. After verifying the writer exited, "
                                 "run unlock --token with the token from .write-lock")
            if source.is_symlink() or (hasattr(source, "is_junction") and source.is_junction()):
                raise ValueError(f"Resolve the linked legacy state entry before importing: {source}")
        return {".gitignore"}

    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as stage:
        snapshot = Path(stage) / "state"
        shutil.copytree(legacy, snapshot, ignore=check_source)
        if (legacy / ".write-lock").exists() or generations() != before:
            raise ValueError("Legacy state is being written; retry after the operation finishes")
        try:
            snapshot.rename(target)
        except OSError:
            if not target.is_dir():
                raise
