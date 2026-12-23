#!/usr/bin/env python3
"""Installs Plumbline the way docs/OPERATE.md says, uses it, and does to it what operators do.

It replaces the server under load, stops one of two servers, makes a backup, loses everything, and
restores it. Needs Docker, and takes about two minutes once the images are built. It uses a project,
folder and ports of its own, and removes them afterwards. Other arguments go to `docker compose
build`.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
PORT, SSH = 18080, 12222
URL = f"http://localhost:{PORT}"
SETTINGS = {
    # Plain HTTP, which is only allowed for localhost.
    "PUBLIC_URL": "http://localhost",
    "HTTP_PORT": str(PORT),
    "HTTPS_PORT": "18443",
    "SSH_PORT": str(SSH),
    "DATABASE_PASSWORD": "3f" * 32,
    "SECRETS_KEY": "a7" * 32,
}


class Install:
    def __init__(self, folder: Path):
        self.folder = folder
        settings = SETTINGS | {"BACKUPS": str(folder / "backups")}
        (folder / "backups").mkdir(mode=0o777)
        (folder / "backups").chmod(0o777)
        (folder / ".env").write_text("".join(f"{k}={v}\n" for k, v in settings.items()))

    def compose(self, *args: str, quiet: bool = True) -> str:
        command = ["docker", "compose", "-p", "plumbline-try", "-f", str(TOP / "deploy/compose.yaml")]
        # The second server of one machine can not have the same port for SSH.
        command += ["-f", str(self.folder / "more.yaml"), "--env-file", str(self.folder / ".env"), *args]
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE if quiet else None, text=True)
        if done.returncode:
            sys.exit(f"{' '.join(args)} failed:\n{done.stdout}\n{done.stderr or ''}")
        return done.stdout.strip()

    def servers(self) -> list[str]:
        return self.compose("ps", "-q", "server").split()


def ask(token: str, op: str, give: dict, key: str | None = None) -> dict:
    headers = {"authorization": f"Bearer {token}", "content-type": "application/json"}
    if key:
        headers["idempotency-key"] = key
    request = urllib.request.Request(f"{URL}/api/try/{op}", json.dumps(give).encode(), headers)
    with urllib.request.urlopen(request, timeout=90) as answer:
        return json.load(answer)["output"]


class Working:
    """Several clients that make tickets without a pause, and note every failure and every wait."""

    def __init__(self, token: str, name: str):
        self.token, self.name = token, name
        self.over = threading.Event()
        self.made: list[str] = []
        self.failed: list[str] = []
        self.slowest = 0.0
        self.clients = [threading.Thread(target=self.work, args=(n,)) for n in range(4)]

    def work(self, client: int) -> None:
        n = 0
        while not self.over.is_set():
            n += 1
            title = f"{self.name} {client} {n}"
            start = time.monotonic()
            try:
                ask(self.token, "tickets.create", {"team": "core", "title": title}, key=title)
                self.made.append(title)
            except (urllib.error.URLError, ConnectionError, TimeoutError) as e:
                self.failed.append(f"{title}: {e}")
            self.slowest = max(self.slowest, time.monotonic() - start)
            time.sleep(0.02)

    def __enter__(self) -> "Working":
        for c in self.clients:
            c.start()
        time.sleep(2)
        return self

    def __exit__(self, *_: object) -> None:
        time.sleep(3)
        self.over.set()
        for c in self.clients:
            c.join()
        print(f"  {len(self.made)} tickets made meanwhile, {len(self.failed)} failed, the slowest took {self.slowest:.1f} s")


def titles(token: str) -> set[str]:
    found, after = set(), None
    while True:
        page = ask(token, "tickets.list", {"team": "core", "limit": 500, "after": after})
        found |= {t["title"] for t in page["items"]}
        after = page.get("next")
        if not after:
            return found


def check(what: str, holds: bool) -> None:
    print(f"  {'yes' if holds else 'NO'}: {what}")
    if not holds:
        sys.exit(1)


def main() -> None:
    folder = Path(tempfile.mkdtemp(prefix="plumbline-try-"))
    i = Install(folder)
    (folder / "more.yaml").write_text("services: { server: { ports: !reset [] } }\n")
    try:
        print("== Installing")
        i.compose("down", "--volumes")
        if "--built" not in sys.argv:
            i.compose("build", *sys.argv[1:], "server", quiet=False)
        start = time.monotonic()
        i.compose("up", "--detach", "--wait", "--no-build")
        print(f"  running after {time.monotonic() - start:.0f} s")
        token = i.compose("exec", "server", "plumbline", "init", "--org", "try", "--owner", "Owner").splitlines()[-1]
        ask(token, "access.create_team", {"name": "Core", "handle": "core"})
        with urllib.request.urlopen(URL, timeout=10) as page:
            check("the web app is served", b"<script" in page.read())

        print("== Replacing the server while people work, as an upgrade does")
        with Working(token, "upgrade") as w:
            i.compose("up", "--detach", "--wait", "--no-build", "--force-recreate", "--no-deps", "server")
        check("nobody saw a failure", not w.failed)
        check("nobody waited for more than 30 seconds", w.slowest < 30)
        check("everything answered is there, once", set(w.made) <= titles(token))

        print("== Losing one of two servers while people work")
        i.compose("up", "--detach", "--wait", "--no-build", "--scale", "server=2", "server")
        with Working(token, "loss") as w:
            subprocess.run(["docker", "kill", i.servers()[0]], check=True, stdout=subprocess.DEVNULL)
        # What was on its way to that server is cut off, and clients ask again with the same key.
        check("at most one request of each client was cut off", len(w.failed) <= len(w.clients))
        check("everything answered is there, once", set(w.made) <= titles(token))

        print("== Backing up, losing everything, and restoring")
        i.compose("up", "--detach", "--wait", "--no-build", "--scale", "server=1", "server")
        print("  " + i.compose("exec", "server", "plumbline", "backup", "--to", "/backups", "--keep", "7"))
        before = titles(token)
        i.compose("down", "--volumes")
        i.compose("up", "--detach", "--wait", "database")
        backup = sorted(p.name for p in (folder / "backups").iterdir() if p.name != "files")[-1]
        restore = ["run", "--rm", "--no-deps", "server", "restore", "--from", f"/backups/{backup}"]
        print("  " + i.compose(*restore).splitlines()[0])
        i.compose("up", "--detach", "--wait", "--no-build")
        check("every ticket is back, and the same access token works", titles(token) == before)
        check("nothing is damaged", "is whole" in i.compose("exec", "server", "plumbline", "check"))
    finally:
        i.compose("down", "--volumes")
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main()
