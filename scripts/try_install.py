#!/usr/bin/env python3
"""Installs Plumbline the way docs/OPERATE.md says, uses it, and does to it what operators do.

It attaches a machine for work, replaces the server under load and in the middle of a run, stops one
of two servers, makes a backup, loses everything, and restores it. Needs Docker, and takes about two minutes once the images are built. It uses a project,
folder and ports of its own, and removes them afterwards. Other arguments go to `docker compose
build`.
"""

import base64
import hashlib
import hmac
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from collections.abc import Callable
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

    def command(self, *args: str) -> list[str]:
        command = ["docker", "compose", "-p", "plumbline-try", "-f", str(TOP / "deploy/compose.yaml")]
        # The second server of one machine can not have the same port for SSH.
        command += ["-f", str(self.folder / "more.yaml"), "--env-file", str(self.folder / ".env"), *args]
        return command

    def pipe(self, args: list[str], give: bytes | None = None) -> bytes:
        return subprocess.run(self.command(*args), input=give, stdout=subprocess.PIPE, check=True).stdout

    def compose(self, *args: str, quiet: bool = True) -> str:
        command = self.command(*args)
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
    request = urllib.request.Request(f"{URL}/api/v1/try/{op}", json.dumps(give).encode(), headers)
    with urllib.request.urlopen(request, timeout=90) as answer:
        return json.load(answer)["output"]


def set_up(mail: Callable[[], str]) -> str:
    return sign_up(URL, "Try", "try", mail)


def sign_up(url: str, name: str, handle: str, mail: Callable[[], str]) -> str:
    """Does what whoever opens a new installation does: an account, and an organization that it owns.

    `mail` gives what the server printed, where the code to type is. Returns an access token."""
    browser = urllib.request.build_opener(urllib.request.HTTPCookieProcessor())

    def send(path: str, give: dict) -> dict:
        request = urllib.request.Request(f"{url}{path}", json.dumps(give).encode(), {"content-type": "application/json"})
        with browser.open(request, timeout=30) as answer:
            return json.load(answer)

    assert send("/auth/start", {})["new"]
    send("/auth/email", {"email": "owner@example.com"})
    for _ in range(60):
        codes = re.findall(r"\b\d{6}\b", mail().partition("Mail to owner@example.com")[2])
        if codes:
            break
        time.sleep(0.5)
    else:
        sys.exit("The code to sign up with was not printed.")
    send("/auth/email/check", {"code": codes[0]})
    app = base64.b32decode(send("/auth/password/new", {})["secret"])
    seal = hmac.new(app, int(time.time() // 30).to_bytes(8), "sha1").digest()
    at = seal[-1] & 15
    shown = f"{(int.from_bytes(seal[at : at + 4]) & 0x7FFFFFFF) % 1_000_000:06}"
    send("/auth/password/set", {"name": "Owner", "password": secrets.token_hex(16), "code": shown})
    send("/api/v1/-/account.create_organization", {"name": name, "handle": handle})
    token = secrets.token_hex(32)
    hashed = hashlib.sha256(token.encode()).hexdigest()
    for _ in range(60):
        try:
            send(f"/api/v1/{handle}/access.add_token", {"name": "Trying it", "hash": hashed})
            return token
        except urllib.error.HTTPError as e:
            # The organization is made just after the answer.
            if e.code not in (401, 404):
                raise
        time.sleep(0.5)
    sys.exit("The organization was not made.")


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
                said = e.read().decode(errors="replace") if isinstance(e, urllib.error.HTTPError) else ""
                self.failed.append(f"{title}: {e} {said}")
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
        for f in self.failed[:3]:
            print(f"    {f}")


def titles(token: str) -> list[str]:
    found, after = [], None
    while True:
        page = ask(token, "tickets.list", {"team": "core", "limit": 500, "after": after})
        found += [t["title"] for t in page["items"]]
        after = page.get("next")
        if not after:
            return sorted(found)


def once(made: list[str], token: str) -> bool:
    there = titles(token)
    return set(made) <= set(there) and len(set(there)) == len(there)


def check(what: str, holds: bool) -> None:
    print(f"  {'yes' if holds else 'NO'}: {what}")
    if not holds:
        sys.exit(1)


RUNNER = "plumbline-try-runner"
WORKFLOW = """
name = "Slow"
on = [{ by_hand = true }]
[[steps]]
id = "count"
image = "docker.io/library/alpine:3.22"
run = "for i in $(seq 20); do echo line $i; sleep 1; done; test $(id -u) = 0 && ! test -e /var/lib/plumbline-runner"
"""


def attach(token: str) -> None:
    """Attaches this machine for work, in a container of its own."""
    key = "a key only for this trial"
    asked = {"place": "org", "name": "Trial", "hash": hashlib.sha256(key.encode()).hexdigest()}
    machine = ask(token, "machines.add", asked)["id"]
    command = ["docker", "run", "--detach", "--name", RUNNER, "--privileged", "--network", "host", "--env", "RUNNER_KEY"]
    more = []
    # Where images can only be fetched through a proxy with a certificate of its own.
    if os.environ.get("HTTPS_PROXY"):
        command += ["--env", "HTTPS_PROXY", "--env", "NO_PROXY=localhost,127.0.0.1"]
        if ca := os.environ.get("SSL_CERT_FILE"):
            command += ["--env", "SSL_CERT_FILE=/ca.pem", "--volume", f"{ca}:/ca.pem:ro"]
            more = ["--ca", "/ca.pem"]
    command += ["plumbline-runner", "start", "--server", URL, "--org", "try", "--machine", machine, *more]
    subprocess.run(command, check=True, stdout=subprocess.DEVNULL, env=os.environ | {"RUNNER_KEY": key})


def push_large(token: str, folder: Path) -> bool:
    """Pushes more than Git sends in one piece. What is random cannot be made smaller on the way."""
    ask(token, "code.create", {"name": "large"})
    code = folder / "code"
    code.mkdir()
    (code / "large").write_bytes(os.urandom(12_000_000))
    named = ["-c", "user.name=Try", "-c", "user.email=owner@example.com"]
    to = URL.replace("://", f"://try:{token}@") + "/git/try/large.git"
    for args in (["init", "-q", "-b", "main"], ["add", "."], [*named, "commit", "-q", "-m", "Large"]):
        subprocess.run(["git", *args], cwd=code, check=True)
    return subprocess.run(["git", "-c", "credential.helper=", "push", "-q", to, "main"], cwd=code).returncode == 0


def run_state(token: str, run: str, wanted: tuple[str, ...], seconds: int) -> dict:
    """The run's only step, once it is in one of these states."""
    for _ in range(seconds):
        step = ask(token, "runs.get", {"run": run})["steps"][0]
        if step["state"] in wanted:
            break
        time.sleep(1)
    return step


def main() -> None:
    folder = Path(tempfile.mkdtemp(prefix="plumbline-try-"))
    i = Install(folder)
    (folder / "more.yaml").write_text("services: { server: { ports: !reset [] } }\n")
    try:
        print("== Installing")
        i.compose("down", "--volumes")
        if "--built" not in sys.argv:
            i.compose("build", *sys.argv[1:], "server", quiet=False)
            build = ["docker", "build", "-f", str(TOP / "deploy/Dockerfile"), "--target", "runner"]
            subprocess.run([*build, *sys.argv[1:], "-t", "plumbline-runner", str(TOP)], check=True)
        start = time.monotonic()
        i.compose("up", "--detach", "--wait", "--no-build")
        print(f"  running after {time.monotonic() - start:.0f} s")
        token = set_up(lambda: i.compose("logs", "--no-log-prefix", "server"))
        ask(token, "access.create_team", {"name": "Core", "handle": "core"})
        with urllib.request.urlopen(URL, timeout=10) as page:
            check("the web app is served", b"<script" in page.read())
        check("a large push arrives", push_large(token, folder))

        print("== Attaching a machine and starting a workflow")
        attach(token)
        workflow = ask(token, "workflows.save", {"place": "team:core", "text": WORKFLOW})["id"]
        ask(token, "workflows.turn_on", {"workflow": workflow})
        run = ask(token, "workflows.start", {"workflow": workflow})["id"]
        step = run_state(token, run, ("running", "failed"), 60)
        check(f"the machine took it ({step['state']}, {step.get('note')})", step["state"] == "running")

        print("== Replacing the server while people and the machine work, as an upgrade does")
        with Working(token, "upgrade") as w:
            i.compose("up", "--detach", "--wait", "--no-build", "--force-recreate", "--no-deps", "server")
        check("nobody saw a failure", not w.failed)
        check("nobody waited for more than 30 seconds", w.slowest < 30)
        check("everything answered is there, once", once(w.made, token))

        step = run_state(token, run, ("passed", "done", "succeeded", "failed"), 60)
        wrote = [line["text"] for line in ask(token, "runs.log", {"run": run, "at": 0})["lines"]]
        if step["state"] == "failed":
            print("\n".join(wrote))
        check(f"the step went on and ended well ({step['state']}, {step.get('note')})", step["state"] != "failed")
        check("nothing that it wrote is missing", [f"line {n}" for n in range(1, 21)] == [w for w in wrote if w.startswith("line")])
        check("it was begun once", step["attempt"] == 1)

        print("== Losing one of two servers while people work")
        i.compose("up", "--detach", "--wait", "--no-build", "--scale", "server=2", "server")
        with Working(token, "loss") as w:
            subprocess.run(["docker", "kill", i.servers()[0]], check=True, stdout=subprocess.DEVNULL)
        # What was on its way to that server is sent to the other one, with the same key.
        check("nobody saw a failure", not w.failed)
        check("everything answered is there, once", once(w.made, token))

        print("== Backing up, losing everything, and restoring")
        i.compose("up", "--detach", "--wait", "--no-build", "--scale", "server=1", "server")
        print("  " + i.compose("exec", "server", "plumbline", "backup", "--to", "/backups", "--keep", "7"))
        names = ("signing-key", "ssh-host-key", "server-key")
        kept = ["-C", "plumbline-files", "--ignore-failed-read"]
        (folder / "keys.tar").write_bytes(i.pipe(["exec", "-T", "server", "tar", "c", *kept, *names]))
        prints = ["exec", "-T", "server", "sh", "-c", "cd plumbline-files && sha256sum *-key"]
        keys = i.compose(*prints)
        before = titles(token)
        i.compose("down", "--volumes")
        i.compose("up", "--detach", "--wait", "database")
        backup = sorted(p.name for p in (folder / "backups").iterdir() if p.name != "files")[-1]
        restore = ["run", "--rm", "--no-deps", "server", "restore", "--from", f"/backups/{backup}"]
        print("  " + i.compose(*restore).splitlines()[0])
        put = ["run", "--rm", "--no-deps", "-T", "--entrypoint", "tar", "server", "x", "-C", "plumbline-files"]
        i.pipe(put, (folder / "keys.tar").read_bytes())
        i.compose("up", "--detach", "--wait", "--no-build")
        check("the keys are the same as before", "signing-key" in keys and i.compose(*prints) == keys)
        check("every ticket is back, and the same access token works", titles(token) == before)
        check("nothing is damaged", "is whole" in i.compose("exec", "server", "plumbline", "check"))
    finally:
        subprocess.run(["docker", "rm", "--force", "--volumes", RUNNER], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        i.compose("down", "--volumes")
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main()
