"""Stage verified, private Windows x64 Git, curl and Mukade in a fresh tools directory.

Git and curl are pinned. Mukade is the suite's own: the latest production release of its repository, unchanged,
never a build of its source (owner's rule of 2026-11-29, ADR-0023).
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import stat
import subprocess
import tempfile
import urllib.request
import zipfile

# Reviewed against the official release API / curl checksum page on 2026-11-15.
# Pin the reviewed assets; a new upstream release never silently changes a build.
GIT_RELEASE = "v2.56.1.windows.1"
GIT_URL = f"https://github.com/git-for-windows/git/releases/download/{GIT_RELEASE}/MinGit-2.56.1-64-bit.zip"
GIT_SHA256 = "4a92850b6e917da4fd010669b614b55dccf5b0ec333a534cc4be4700dfefdafd"
GIT_RECORD = f"https://api.github.com/repos/git-for-windows/git/releases/tags/{GIT_RELEASE}"
CURL_VERSION = "8.23.0_9"
CURL_FOLDER = f"curl-{CURL_VERSION}-win64-mingw"
CURL_URL = f"https://curl.se/windows/dl-{CURL_VERSION}/{CURL_FOLDER}.zip"
CURL_SHA256 = "89cb71930f4242d884e8e349463455932ab1d089b20f4f99318261a3cbff9167"
CURL_RECORD = CURL_URL + ".txt"
# GitHub's latest release is never a draft or a pre-release.
MUKADE_RELEASES = "https://api.github.com/repos/acaprino/mukade/releases"
# What `mukade harnesses --json` must answer for muroctl to read it (crates/muro-desktop-runtime/src/discovery.rs).
MUKADE_SCHEMA = "mukade.harnesses/1"


def inspected_zip(data: bytes, digest: str, name: str) -> zipfile.ZipFile:
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"{name} archive SHA-256 differs from official release record")
    archive = zipfile.ZipFile(io.BytesIO(data))
    seen: set[str] = set()
    for entry in archive.infolist():
        normalized = entry.filename.replace("\\", "/")
        path = PurePosixPath(normalized)
        if (path.is_absolute() or any(p in ("..", ".") or ":" in p for p in path.parts)
                or stat.S_ISLNK(entry.external_attr >> 16)):
            archive.close()
            raise ValueError(f"Unsafe archive path: {entry.filename}")
        key = normalized.rstrip("/").casefold()
        if key in seen:
            archive.close()
            raise ValueError(f"Unsafe archive path: duplicate {entry.filename}")
        seen.add(key)
    return archive


def check_tools(root: Path) -> dict[str, str]:
    checked = {}
    for name, executable in (("git", root / "git/cmd/git.exe"), ("curl", root / "curl/bin/curl.exe")):
        result = subprocess.run(
            [str(executable), "--version"], check=True, text=True,
            capture_output=True, timeout=30,
            creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
        )
        first = result.stdout.splitlines()[0] if result.stdout else ""
        if not first.startswith("git version " if name == "git" else "curl "):
            raise ValueError(f"Unexpected {name} executable response: {first}")
        checked[name] = first
    return checked


def mukade_record(release: dict) -> dict:
    """The portable zip of a Mukade release, with the SHA-256 GitHub records for it."""
    tag = release["tag_name"]
    name = f"Mukade-{tag.removeprefix('v')}-windows-x64.zip"
    asset = next((a for a in release["assets"] if a["name"] == name), None)
    if asset is None:
        raise ValueError(f"Mukade {tag} has no {name}")
    algorithm, _, digest = (asset.get("digest") or "").partition(":")
    if algorithm != "sha256" or not digest:
        raise ValueError(f"GitHub records no SHA-256 for {name}")
    return {"release": tag, "url": asset["browser_download_url"], "sha256": digest,
            "checksum_record": f"{MUKADE_RELEASES}/tags/{tag}"}


def run_mukade(executable: Path, *args: str) -> dict:
    """What Mukade prints as JSON. Its own files go to a folder beside it, which the caller throws away."""
    result = subprocess.run(
        [str(executable), *args], check=True, capture_output=True, timeout=120,
        env={**os.environ, "MUKADE_DATA_DIR": str(executable.parent / "data")},
        creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
    )
    return json.loads(result.stdout)


def extract_mukade(out: Path, record: dict, archive: bytes) -> str:
    """Write `mukade.exe` and its license to `out`, once the program is the release's and answers as muroctl reads it."""
    with inspected_zip(archive, record["sha256"], "Mukade") as mukade_zip:
        if not {"Mukade/mukade.exe", "Mukade/LICENSE"}.issubset(mukade_zip.namelist()):
            raise ValueError("Mukade archive lacks its executable or license")
        program, license_text = mukade_zip.read("Mukade/mukade.exe"), mukade_zip.read("Mukade/LICENSE")
    with tempfile.TemporaryDirectory(prefix=".muro-mukade-") as work:
        executable = Path(work).resolve() / "mukade.exe"
        executable.write_bytes(program)
        identity = run_mukade(executable, "--identity")
        if (identity.get("name"), identity.get("version")) != ("mukade", record["release"].removeprefix("v")):
            raise ValueError(f"Mukade {record['release']} says it is {identity}")
        try:
            schema = run_mukade(executable, "harnesses", "claude_code", "--json").get("schema")
        except (subprocess.CalledProcessError, ValueError) as error:
            raise ValueError(f"Mukade {record['release']} does not answer `harnesses --json`") from error
        if schema != MUKADE_SCHEMA:
            raise ValueError(f"Mukade {record['release']} answers {schema}, muroctl reads {MUKADE_SCHEMA}")
    (out / "mukade.exe").write_bytes(program)
    (out / "mukade-LICENSE.txt").write_bytes(license_text)
    return f"mukade {identity['version']}"


def stage(out: Path, git_archive: bytes, curl_archive: bytes, mukade: dict, mukade_archive: bytes) -> dict:
    out = out.resolve()
    if out.exists():
        raise FileExistsError(f"Refusing to replace existing tools: {out}")
    with inspected_zip(git_archive, GIT_SHA256, "MinGit") as git_zip, inspected_zip(curl_archive, CURL_SHA256, "curl") as curl_zip:
        # Validate both archives and required license/binary entries before writing any output.
        if not {"cmd/git.exe", "LICENSE.txt"}.issubset(git_zip.namelist()):
            raise ValueError("MinGit archive lacks its executable or license")
        if not {f"{CURL_FOLDER}/bin/curl.exe", f"{CURL_FOLDER}/COPYING.txt"}.issubset(curl_zip.namelist()):
            raise ValueError("curl archive lacks its executable or license")
        out.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix=".muro-tools-", dir=out.parent) as work:
            staging = Path(work)
            git_zip.extractall(staging / "git")
            curl_zip.extractall(staging / "curl-release")
            (staging / "curl-release" / CURL_FOLDER).rename(staging / "curl")
            # Keep full upstream trees: runtime DLLs, CA certificates, licenses and notices.
            checked = check_tools(staging)
            checked["mukade"] = extract_mukade(staging, mukade, mukade_archive)
            provenance = {
                "git": {"release": GIT_RELEASE, "url": GIT_URL, "sha256": GIT_SHA256, "checksum_record": GIT_RECORD},
                "curl": {"version": CURL_VERSION, "url": CURL_URL, "sha256": CURL_SHA256, "checksum_record": CURL_RECORD},
                "mukade": mukade,
                "checked": checked,
            }
            (staging / "PROVENANCE.json").write_text(json.dumps(provenance, indent=2), encoding="utf-8")
            # mkdir is the final exclusive reservation, so concurrent builds cannot overwrite.
            out.mkdir()
            for name in ("git", "curl", "mukade.exe", "mukade-LICENSE.txt", "PROVENANCE.json"):
                shutil.move(str(staging / name), str(out / name))
    return provenance


def download(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "Muro-desktop-tooling"})
    # GitHub answers few anonymous calls to its API from one address, and a CI runner's address is shared.
    if url.startswith("https://api.github.com/") and os.environ.get("GH_TOKEN"):
        request.add_unredirected_header("Authorization", f"Bearer {os.environ['GH_TOKEN']}")
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--git-archive", type=Path)
    parser.add_argument("--curl-archive", type=Path)
    parser.add_argument("--only-mukade", action="store_true", help="Mukade alone: what the Rust tests run against")
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f"Output already exists: {args.out}")
    mukade = mukade_record(json.loads(download(f"{MUKADE_RELEASES}/latest")))
    mukade_archive = download(mukade["url"])
    if args.only_mukade:
        args.out.mkdir(parents=True)
        print(json.dumps({"out": str(args.out.resolve()), "mukade": mukade,
                          "checked": extract_mukade(args.out, mukade, mukade_archive)}, indent=2))
        return
    git = args.git_archive.read_bytes() if args.git_archive else download(GIT_URL)
    curl = args.curl_archive.read_bytes() if args.curl_archive else download(CURL_URL)
    result = stage(args.out, git, curl, mukade, mukade_archive)
    print(json.dumps({"out": str(args.out.resolve()), **result}, indent=2))


if __name__ == "__main__":
    main()
