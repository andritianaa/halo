#!/usr/bin/env python3
"""Publishes a release of Halo on its site, where installed copies find it.

  publish.py Halo-Setup.exe --version 1.0.0 --notes notes.md [--prerelease] [--web /srv/halo/www]

Signs the installer with the update key, puts it under download/v<version>/ and adds it to
updates/releases.json. The symbols folder beside the installer, if there is one, is kept out of the
site for server/crash/show.py. Halo installs nothing that this key did not sign, so whoever holds the
key can update every copy: it stays on the server, readable by root only, with a backup.
"""
import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

NAME = "Halo-Setup.exe"
LIMIT = 500 * 1024 * 1024
PUBLIC_KEY = Path(__file__).resolve().parents[2] / "Security" / "update-public-key.pem"


def openssl(*arguments, data=None):
    return subprocess.run(["openssl", *arguments], input=data, capture_output=True, check=True).stdout


def raw_signature(der):
    """OpenSSL writes a signature as two DER integers; Halo expects their 32 bytes each."""
    numbers, at = [], 2
    for _ in range(2):
        assert der[at] == 2
        size = der[at + 1]
        numbers.append(der[at + 2 : at + 2 + size].lstrip(b"\0").rjust(32, b"\0"))
        at += 2 + size
    assert at == len(der) and all(len(number) == 32 for number in numbers)
    return b"".join(numbers)


def sign(payload, key):
    with tempfile.TemporaryDirectory() as folder:
        signature = Path(folder) / "signature"
        signature.write_bytes(openssl("dgst", "-sha256", "-sign", str(key), data=payload))
        # The key inside Halo is the one that counts: an update signed by another is refused.
        openssl("dgst", "-sha256", "-verify", str(PUBLIC_KEY), "-signature", str(signature), data=payload)
        return raw_signature(signature.read_bytes())


def write(path, content):
    """Replaces a file at once, so that nobody downloads half of it."""
    partial = path.with_name(path.name + ".partial")
    partial.write_bytes(content)
    partial.chmod(0o644)
    partial.replace(path)


def numbers(version):
    return tuple(int(part) for part in re.match(r"[0-9.]+", version)[0].split("."))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("installer", type=Path)
    parser.add_argument("--version", required=True)
    parser.add_argument("--notes", required=True, type=Path)
    parser.add_argument("--prerelease", action="store_true")
    parser.add_argument("--web", type=Path, default=Path("/srv/halo/www"))
    parser.add_argument("--symbols", type=Path, default=Path("/srv/halo/symbols"))
    parser.add_argument("--key", type=Path, default=Path("/etc/halo/update-signing-key.pem"))
    options = parser.parse_args()
    version = options.version
    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?", version):
        sys.exit("The version must look like 1.2.3 or 1.2.3-beta.1")
    installer = options.installer.read_bytes()
    if options.installer.name != NAME or not installer.startswith(b"MZ") or len(installer) > LIMIT:
        sys.exit(f"Expected a Windows program named {NAME}, of 500 MB at most")
    if version.split("-")[0].encode("utf-16-le") not in installer:
        sys.exit(f"This installer does not say it is version {version}")

    feed = options.web / "updates" / "releases.json"
    releases = json.loads(feed.read_text("utf-8")) if feed.exists() else []
    if any(release["tag_name"] == f"v{version}" for release in releases):
        sys.exit(f"v{version} is already published; a release never changes, so use a new number")
    if not options.prerelease and any(
        numbers(release["tag_name"][1:]) > numbers(version)
        for release in releases
        if not release["prerelease"]
    ):
        sys.exit("A later version is already published")

    manifest = json.dumps(
        {
            "SchemaVersion": 1,
            "Version": version,
            "InstallerName": NAME,
            "Size": len(installer),
            "Sha256": hashlib.sha256(installer).hexdigest(),
        }
    ).encode()
    signature = sign(manifest, options.key)

    folder = options.web / "download" / f"v{version}"
    folder.mkdir(parents=True, exist_ok=True)
    write(folder / NAME, installer)
    # The site offers the same file under a name that says its version; updates keep the plain name.
    named = folder / f"Halo-Setup-{version}.exe"
    named.unlink(missing_ok=True)
    named.symlink_to(NAME)
    write(folder / f"{NAME}.manifest.json", manifest)
    write(folder / f"{NAME}.manifest.sig", signature)
    if not options.prerelease:
        latest = options.web / "download" / "latest"
        partial = latest.with_name("latest.partial")
        partial.unlink(missing_ok=True)
        partial.symlink_to(folder.name)
        partial.replace(latest)
    symbols = options.installer.parent / "symbols"
    if symbols.is_dir():
        shutil.copytree(symbols, options.symbols / version, dirs_exist_ok=True)
    # The feed comes last: what it announces is already there to download.
    entry = {
        "tag_name": f"v{version}",
        "name": f"Halo {version}",
        "body": options.notes.read_text("utf-8"),
        "draft": False,
        "prerelease": options.prerelease,
        "published_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "size": len(installer),
        "sha256": hashlib.sha256(installer).hexdigest(),
    }
    feed.parent.mkdir(parents=True, exist_ok=True)
    write(feed, json.dumps([entry, *releases], ensure_ascii=False, indent=1).encode())
    print(f"Halo {version} is published, {len(installer) / 1e6:.0f} MB")


if __name__ == "__main__":
    main()
