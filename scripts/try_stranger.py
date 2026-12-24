#!/usr/bin/env python3
"""Installs Plumbline with nothing but the commands in docs/OPERATE.md, and does journey J1 on it.

PRODUCT.md, section 9: a stranger can install it and complete J1 following only what is public. The
commands are read out of the page and run as they stand there, so a mistake in them fails here. What a
reader has to fill in is filled in, and is printed with a "+". Then a browser sets it up and goes
through J1, with a machine attached as the page says.

Needs Docker, root, and ports 80, 443 and 2222, which the page takes for granted. It uses a project and a
folder of its own, and removes them afterwards. With --main it clones from GitHub, and otherwise what is
committed here. FILM=1 makes films of it. KEEP=1 waits before it removes everything, to look around.
"""

import hashlib
import json
import os
import re
import secrets
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
PAGE = TOP / "docs/OPERATE.md"
HOME = "https://github.com/franleplant/github_linear_ci_factory"
URL, ORG = "http://localhost", "acme"


def commands(heading: str) -> list[str]:
    """The first commands under a heading of the page."""
    under = PAGE.read_text().split(f"\n{heading}\n", 1)[1]
    block = under.split("```sh\n", 1)[1].split("\n```", 1)[0]
    return block.replace("\\\n", " ").splitlines()


class Stranger:
    """Someone in a terminal, who copies what the page says."""

    def __init__(self, folder: Path):
        self.at = folder
        self.env = os.environ | {"COMPOSE_PROJECT_NAME": "plumbline-stranger"}
        if "--main" not in sys.argv:
            # The same address leads here, so that the page can be tried before it is on main.
            here = {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": f"url.{TOP.as_uri()}.insteadOf", "GIT_CONFIG_VALUE_0": HOME}
            self.env |= here

    def run(self, line: str, filled_in: bool = False) -> str:
        print(f"{'+' if filled_in else '$'} {line}", flush=True)
        where = self.at / ".where"
        # A terminal that is root's already may have no sudo.
        script = f'command -v sudo > /dev/null || sudo() {{ "$@"; }}\nset -e\n{line}\npwd > {where}'
        done = subprocess.run(["bash", "-c", script], cwd=self.at, env=self.env, text=True, stdout=subprocess.PIPE)
        if done.returncode:
            sys.exit(f"That failed, so a stranger would be stuck here.\n{done.stdout[-3000:]}")
        now = Path(where.read_text().strip())
        where.unlink()
        self.at = now
        return done.stdout


def letters(at: Path, folder: Path, env: dict[str, str], over: threading.Event) -> None:
    """Without a mail server the page says to read the log. Puts what is printed there where the browser script looks."""
    known = 0
    while not over.wait(0.5):
        log = subprocess.run(["docker", "compose", "logs", "--no-log-prefix", "server"], cwd=at, env=env, text=True, capture_output=True).stdout
        all_there = re.findall(r"^--- Mail to (\S+): (.*?)\n(.*?)\n---$", log, re.S | re.M)
        for to, subject, body in all_there[known:]:
            known += 1
            half = folder / f"{known}.part"
            half.write_text(json.dumps({"to": to, "subject": subject, "body": body}))
            half.rename(folder / f"{known:08}.json")


def attach(who: Stranger, token: str) -> None:
    """Adds a machine, which the page Machines does on screen, and starts it as docs/OPERATE.md says."""
    key = secrets.token_hex(32)
    give = {"place": "org", "name": "Build machine", "hash": hashlib.sha256(key.encode()).hexdigest()}
    headers = {"authorization": f"Bearer {token}", "content-type": "application/json"}
    request = urllib.request.Request(f"{URL}/api/v1/{ORG}/machines.add", json.dumps(give).encode(), headers)
    with urllib.request.urlopen(request, timeout=30) as answer:
        machine = json.load(answer)["output"]["id"]
    who.env["RUNNER_KEY"] = key
    build, start = commands("### A machine for work")
    who.run("cd ..", filled_in=True)
    who.run(build)
    # What the page says about a single computer.
    more = "--network host --name plumbline-stranger-runner"
    ca = os.environ.get("SSL_CERT_FILE") if os.environ.get("HTTPS_PROXY") else None
    if ca:
        # Only where images are fetched through a proxy with a certificate of its own.
        more += f" --env HTTPS_PROXY --env NO_PROXY=localhost,127.0.0.1 --env SSL_CERT_FILE=/ca.pem --volume {ca}:/ca.pem:ro"
    start = start.replace("docker run", f"docker run {more}").replace("--volume runner:", "--volume plumbline-stranger-runner:")
    start = start.replace("https://plumbline.example.com", URL).replace("--machine ID", f"--machine {machine}")
    who.run(start + (" --ca /ca.pem" if ca else ""), filled_in=True)


def browser(env: dict[str, str], *args: str) -> None:
    done = subprocess.run(["npx", "playwright", "test", "--trace", "off", *args], cwd=TOP / "web", env=env)
    if done.returncode:
        sys.exit("A stranger would be stuck here.")


def remove() -> None:
    """Everything that this program has installed, also by an earlier try that was cut short."""
    name = "plumbline-stranger"
    for what in (["rm", "--force", "--volumes", f"{name}-runner"], ["volume", "rm", "--force", f"{name}-runner"], ["compose", "--project-name", name, "down", "--volumes"]):
        subprocess.run(["docker", *what], cwd="/", capture_output=True)


def main() -> None:
    remove()
    folder = Path(tempfile.mkdtemp(prefix="plumbline-stranger-"))
    (folder / "mail").mkdir()
    who = Stranger(folder)
    over = threading.Event()
    token = secrets.token_hex(32)
    deploy = folder / "plumbline/deploy"
    # Where containers find what runs beside them: the stand-in for a model.
    host = subprocess.run(["docker", "network", "inspect", "bridge", "-f", "{{(index .IPAM.Config 0).Gateway}}"], check=True, text=True, capture_output=True).stdout.strip()
    try:
        began = time.monotonic()
        for line in commands("## On one machine"):
            who.run(line)
            if line.startswith("cp example.env"):
                who.run(f"sed -i 's|^PUBLIC_URL=.*|PUBLIC_URL={URL}|' .env", filled_in=True)
                for name in ("DATABASE_PASSWORD", "SECRETS_KEY"):
                    who.run(f"sed -i \"s|^{name}=.*|{name}=$(openssl rand -hex 32)|\" .env", filled_in=True)
                # Not from the page: J1 has a script in place of a model, and that runs on this machine.
                who.run(f"echo REACH_INSIDE={host} >> .env", filled_in=True)
        print(f"Installed after {time.monotonic() - began:.0f} s.", flush=True)
        threading.Thread(target=letters, args=(deploy, folder / "mail", who.env, over), daemon=True).start()
        env = os.environ | {"E2E_URL": URL, "PUBLIC_URL": URL, "E2E_ORG": ORG, "E2E_TOKEN": token, "MAIL_DIR": str(folder / "mail")}
        env |= {"JOURNEYS": "1", "MIND_HOST": host, "ATTACHED": "1", "RECORD": os.environ.get("FILM", "")}
        browser(env, "--project=setup")
        attach(who, token)
        browser(env, "--project=journeys", "--no-deps", "journeys/j1.spec")
        print("A stranger gets through J1 with what the page says.")
    finally:
        if os.environ.get("KEEP"):
            print(f"It is still at {URL}, and what programs sign in with is {token}. End this program to remove it.", flush=True)
            ended = threading.Event()
            for s in (signal.SIGINT, signal.SIGTERM):
                signal.signal(s, lambda *_: ended.set())
            while not ended.wait(1):
                pass
        over.set()
        remove()
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main()
