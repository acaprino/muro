from pathlib import Path
import hashlib
import importlib.util
import io
import zipfile

import pytest

spec = importlib.util.spec_from_file_location("desktop_tools", Path(__file__).parents[1] / "scripts" / "desktop_tools.py")
tools = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tools)


def archive(entries):
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as zf:
        for name, content in entries.items():
            zf.writestr(name, content)
    return buffer.getvalue()


def fixtures(monkeypatch, extra=None):
    git = archive({"cmd/git.exe": "git", "LICENSE.txt": "git-license", **(extra or {})})
    curl = archive({f"{tools.CURL_FOLDER}/bin/curl.exe": "curl", f"{tools.CURL_FOLDER}/COPYING.txt": "curl-license"})
    monkeypatch.setattr(tools, "GIT_SHA256", hashlib.sha256(git).hexdigest())
    monkeypatch.setattr(tools, "CURL_SHA256", hashlib.sha256(curl).hexdigest())
    monkeypatch.setattr(tools, "check_tools", lambda root: {"git": "git version test", "curl": "curl test"})
    return git, curl


MUKADE = {"Mukade/mukade.exe": "program", "Mukade/LICENSE": "mukade-license", "Mukade/mukade-ui.exe": "window"}


def mukade(monkeypatch, entries=MUKADE, identity=None, schema=tools.MUKADE_SCHEMA):
    """The zip of a release v9.9.9, its record, and what its program answers."""
    data = archive(entries)
    record = {"release": "v9.9.9", "sha256": hashlib.sha256(data).hexdigest()}
    answers = {"--identity": identity or {"name": "mukade", "version": "9.9.9"}, "harnesses": {"schema": schema}}
    monkeypatch.setattr(tools, "run_mukade", lambda executable, *args: answers[args[0]])
    return record, data


def test_bad_digest_leaves_no_output(tmp_path):
    with pytest.raises(ValueError, match="SHA-256"):
        tools.stage(tmp_path / "tools", b"untrusted", b"untrusted", {"sha256": ""}, b"untrusted")
    assert not (tmp_path / "tools").exists()


def test_existing_tools_are_never_replaced(tmp_path, monkeypatch):
    git, curl = fixtures(monkeypatch)
    out = tmp_path / "tools"
    out.mkdir()
    (out / "sentinel").write_text("keep")
    with pytest.raises(FileExistsError):
        tools.stage(out, git, curl, *mukade(monkeypatch))
    assert (out / "sentinel").read_text() == "keep"


@pytest.mark.parametrize("name", ["../escape", "cmd/../../escape", "C:/outside", "cmd/file:stream", "..\\outside"])
def test_unsafe_zip_paths_are_rejected_before_extraction(tmp_path, monkeypatch, name):
    git, curl = fixtures(monkeypatch, {name: "unsafe"})
    with pytest.raises(ValueError, match="Unsafe archive path"):
        tools.stage(tmp_path / "tools", git, curl, *mukade(monkeypatch))
    assert not (tmp_path / "tools").exists()


def test_stages_whole_licensed_archives_and_records_verified_hashes(tmp_path, monkeypatch):
    git, curl = fixtures(monkeypatch)
    record, data = mukade(monkeypatch)
    result = tools.stage(tmp_path / "tools", git, curl, record, data)
    assert (tmp_path / "tools/git/cmd/git.exe").is_file()
    assert (tmp_path / "tools/git/LICENSE.txt").read_text() == "git-license"
    assert (tmp_path / "tools/curl/COPYING.txt").read_text() == "curl-license"
    assert result["git"]["sha256"] == hashlib.sha256(git).hexdigest()
    assert result["curl"]["sha256"] == hashlib.sha256(curl).hexdigest()
    assert result["checked"]["git"] == "git version test"
    # Mukade's program is the release's, byte for byte; the window is not taken.
    assert (tmp_path / "tools/mukade.exe").read_text() == "program"
    assert (tmp_path / "tools/mukade-LICENSE.txt").read_text() == "mukade-license"
    assert sorted(p.name for p in (tmp_path / "tools").iterdir()) == ["PROVENANCE.json", "curl", "git", "mukade-LICENSE.txt", "mukade.exe"]
    assert result["mukade"] == record
    assert result["checked"]["mukade"] == "mukade 9.9.9"


def test_failed_executable_probe_does_not_publish_tools(tmp_path, monkeypatch):
    git, curl = fixtures(monkeypatch)

    def fail(_):
        raise RuntimeError("executable did not run")

    monkeypatch.setattr(tools, "check_tools", fail)
    with pytest.raises(RuntimeError, match="executable did not run"):
        tools.stage(tmp_path / "tools", git, curl, *mukade(monkeypatch))
    assert not (tmp_path / "tools").exists()


def test_zip_symlink_is_rejected(tmp_path, monkeypatch):
    _, curl = fixtures(monkeypatch)
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as zf:
        entry = zipfile.ZipInfo("linked")
        entry.create_system = 3
        entry.external_attr = 0o120777 << 16
        zf.writestr(entry, "../../outside")
    git = buffer.getvalue()
    monkeypatch.setattr(tools, "GIT_SHA256", hashlib.sha256(git).hexdigest())
    with pytest.raises(ValueError, match="Unsafe archive path"):
        tools.stage(tmp_path / "tools", git, curl, *mukade(monkeypatch))
    assert not (tmp_path / "tools").exists()


def release(**asset):
    portable = {"name": "Mukade-0.6.0-windows-x64.zip", "digest": "sha256:abc", "browser_download_url": "https://host/zip", **asset}
    return {"tag_name": "v0.6.0", "assets": [{"name": "Mukade-0.6.0-setup.exe", "digest": "sha256:no"}, portable]}


def test_the_portable_zip_of_the_release_is_taken_with_the_digest_github_records():
    record = tools.mukade_record(release())
    assert (record["release"], record["url"], record["sha256"]) == ("v0.6.0", "https://host/zip", "abc")
    assert record["checksum_record"].endswith("/acaprino/mukade/releases/tags/v0.6.0")


@pytest.mark.parametrize("asset, reason", [({"name": "other.zip"}, "has no"), ({"digest": None}, "no SHA-256"), ({"digest": "md5:abc"}, "no SHA-256")])
def test_a_release_without_its_zip_or_its_digest_is_refused(asset, reason):
    with pytest.raises(ValueError, match=reason):
        tools.mukade_record(release(**asset))


@pytest.mark.parametrize("changes, reason", [
    ({"entries": {"Mukade/mukade.exe": "program"}}, "license"),
    ({"identity": {"name": "mukade", "version": "9.9.8"}}, "says it is"),
    ({"schema": "mukade.harnesses/2"}, "muroctl reads"),
])
def test_a_mukade_muroctl_cannot_use_stops_the_build(tmp_path, monkeypatch, changes, reason):
    git, curl = fixtures(monkeypatch)
    with pytest.raises(ValueError, match=reason):
        tools.stage(tmp_path / "tools", git, curl, *mukade(monkeypatch, **changes))
    assert not (tmp_path / "tools").exists()


def test_a_mukade_that_has_no_json_form_is_named(tmp_path, monkeypatch):
    record, data = mukade(monkeypatch)

    def answer(executable, *args):
        if args[0] == "--identity":
            return {"name": "mukade", "version": "9.9.9"}
        raise tools.subprocess.CalledProcessError(1, "mukade", stderr=b"--json is supported only by work")

    monkeypatch.setattr(tools, "run_mukade", answer)
    with pytest.raises(ValueError, match="Mukade v9.9.9 does not answer `harnesses --json`"):
        tools.extract_mukade(tmp_path, record, data)
    assert not list(tmp_path.iterdir())


def test_another_file_under_the_name_of_the_release_is_refused(tmp_path, monkeypatch):
    record, data = mukade(monkeypatch)
    with pytest.raises(ValueError, match="SHA-256"):
        tools.extract_mukade(tmp_path, record, data + b"x")
    assert not list(tmp_path.iterdir())
