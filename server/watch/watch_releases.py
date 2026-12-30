#!/usr/bin/env python3
"""Emails when one of the projects Halo is built on publishes a new release.

Settings come from the environment (see halo-watch.service):
  HALO_WATCH_REPOS   GitHub projects, separated by spaces (owner/name)
  HALO_WATCH_TO      who receives the email
  HALO_WATCH_FROM    who sends it; the mail server must accept this sender
  HALO_WATCH_SMTP    mail server, port 25 with STARTTLS
  STATE_DIRECTORY    where the releases already announced are kept (set by systemd)

  --dry-run   print the emails instead of sending them, and remember nothing
  --hello     send one email listing the current releases, to check that mail arrives
"""
import json
import os
import re
import smtplib
import ssl
import sys
import urllib.request
from email.message import EmailMessage
from email.utils import formatdate, make_msgid
from pathlib import Path

TIMEOUT = 20
NOTES_LIMIT = 6000


def releases(repo):
    """Published releases of `repo`, newest first."""
    request = urllib.request.Request(
        f"https://api.github.com/repos/{repo}/releases?per_page=20",
        headers={"Accept": "application/vnd.github+json", "User-Agent": "release-watch"},
    )
    with urllib.request.urlopen(request, timeout=TIMEOUT) as response:
        found = json.load(response)
    return [release for release in found if not release["draft"]]


def one_line(text):
    """Names come from other people: a line break in one must not add a mail header."""
    return re.sub(r"\s+", " ", text or "").strip()[:150]


def describe(repo, release, previous):
    tag = release["tag_name"]
    lines = [
        f"{repo} : {one_line(release['name']) or tag}",
        f"Version : {tag}" + ("  (préversion)" if release["prerelease"] else ""),
        f"Date : {release['published_at']}",
        f"Page : https://github.com/{repo}/releases/tag/{tag}",
    ]
    if previous:
        lines.append(f"Changements : https://github.com/{repo}/compare/{previous}...{tag}")
    notes = (release["body"] or "").strip()
    if notes:
        lines += ["", notes[:NOTES_LIMIT] + ("\n[…]" if len(notes) > NOTES_LIMIT else "")]
    return "\n".join(lines)


def send(subject, body, dry_run):
    message = EmailMessage()
    message["Subject"] = one_line(subject)
    message["From"] = f"Halo <{os.environ['HALO_WATCH_FROM']}>"
    message["To"] = os.environ["HALO_WATCH_TO"]
    message["Date"] = formatdate(localtime=True)
    message["Message-ID"] = make_msgid(domain=os.environ["HALO_WATCH_FROM"].split("@")[1])
    message["Auto-Submitted"] = "auto-generated"
    message.set_content(body)
    if dry_run:
        print(message.as_bytes().decode("utf-8", "replace"))
        return
    with smtplib.SMTP(os.environ["HALO_WATCH_SMTP"], 25, timeout=TIMEOUT) as server:
        server.starttls(context=ssl.create_default_context())
        server.send_message(message)


def main():
    dry_run = "--dry-run" in sys.argv
    hello = "--hello" in sys.argv
    state_file = Path(os.environ["STATE_DIRECTORY"]) / "seen.json"
    seen = json.loads(state_file.read_text()) if state_file.exists() else {}
    failures = 0
    current = []
    for repo in os.environ["HALO_WATCH_REPOS"].split():
        try:
            found = releases(repo)
        except (OSError, ValueError) as error:
            print(f"{repo}: {error}", file=sys.stderr)
            failures += 1
            continue
        if found:
            current.append(describe(repo, found[0], None))
        known = seen.get(repo)
        if known is None:
            # First time: these releases are already out, only later ones are news.
            seen[repo] = [release["id"] for release in found]
        else:
            fresh = [release for release in found if release["id"] not in known]
            older = next((r["tag_name"] for r in found if r["id"] in known), None)
            for release in reversed(fresh):
                name = repo.split("/")[1]
                subject = f"Nouvelle version de {name} : {release['tag_name']}"
                send(subject, describe(repo, release, older), dry_run)
                known.append(release["id"])
                older = release["tag_name"]
                if not dry_run:
                    save(state_file, seen)
            # A deleted release must not be forgotten early, nor the list grow forever.
            seen[repo] = known[-200:]
        if not dry_run:
            save(state_file, seen)
    if hello:
        intro = "Ce message confirme que l'alerte fonctionne. Versions actuelles :\n\n"
        send("Alerte releases activée", intro + "\n\n---\n\n".join(current), dry_run)
    return 1 if failures else 0


def save(path, seen):
    partial = path.with_suffix(".tmp")
    partial.write_text(json.dumps(seen, indent=1))
    partial.replace(path)


if __name__ == "__main__":
    sys.exit(main())
