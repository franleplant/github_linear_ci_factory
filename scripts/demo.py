#!/usr/bin/env python3
"""Starts a Plumbline on this computer with a small team at work in it, to look around in.

  scripts/demo.py             Its agents think with the practice model, which needs no key and has prepared
                              answers for a few tasks. It says what to try.
  scripts/demo.py --real      They think with a real model. It asks for the key, which is not shown and not
                              written down anywhere but sealed in this Plumbline.
  scripts/demo.py stop        Stops it. Start it again to go on where you were.
  scripts/demo.py remove      Removes it, with everything in it.

It needs Docker with Compose, and 8 GB of memory. The first time takes 10 to 20 minutes, because
everything is built.

--real takes an API key of the Claude Console. For another service that speaks the chat completions
protocol, add its address and model:

  scripts/demo.py --real --address https://openrouter.ai/api/v1 --model NAME

A program can give the key as MODEL_KEY. The organization may spend 10 dollars in 30 days, which can be changed
under Usage. For programs, there are also:

  scripts/demo.py fill --url URL --org NAME --token TOKEN --practice ADDRESS
                              Puts the same team into a Plumbline that runs already.
  scripts/demo.py check --url URL --org NAME --token TOKEN
                              Reports a bug to its agent as a person would, and waits for a tested pull request.
"""

import argparse
import getpass
import hashlib
import json
import os
import re
import secrets
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

from try_install import sign_up

TOP = Path(__file__).resolve().parent.parent
SHOP = TOP / "web/e2e/journeys/shop"
# Remembers which machine does the work, so that the same demo can be started again.
STATE = TOP / "deploy/demo.env"
PORT = os.environ.get("DEMO_PORT", "8080")
URL = f"http://localhost:{PORT}"
IMAGE = "docker.io/library/node:22-bookworm"
DOLLARS = 10
# The demo shows all of them. An organization of your own chooses.
USES = ["agents", "drafts", "answers", "suggestions", "retellings", "descriptions"]

CHECK = f"""name = "Check"
about = "Tests the shop."
on = [{{ event = "pull.tried" }}, {{ event = "queue.testing" }}]

[[steps]]
id = "test"
name = "Test"
image = "{IMAGE}"
run = \"\"\"
mkdir -p out
node --test --test-reporter=spec --test-reporter-destination=stdout --test-reporter=junit --test-reporter-destination=out/tests.xml
\"\"\"
check = "test"
keep = [{{ path = "out/tests.xml", format = "junit" }}]
"""
REPORT = "When I add the same tea twice, the page asks me to pay for one only."


def to_try(home: str, made: dict) -> str:
    return f"""
Try these:

1. Tell an agent about a bug. In {home}/chat/c/{made["channel"]} write:

     @Mechanic {REPORT}

   Choose Mechanic from the list that opens. It makes a ticket, repairs the bug, tests it and opens a
   pull request, which Reviewer then looks at. Read the pull request, and merge it.

2. Give an agent a ticket. Assign this one to Builder: {home}/tickets/t/{made["ticket"]}

3. Have a goal broken down, and choose Planner to propose: {home}/tickets/tea/proposals
"""


class Plumbline:
    """One organization, for whoever has the token."""

    def __init__(self, url: str, org: str, token: str):
        self.url, self.org, self.token = url, org, token

    def use(self, op: str, **give: object) -> dict:
        headers = {"authorization": f"Bearer {self.token}", "content-type": "application/json"}
        request = urllib.request.Request(f"{self.url}/api/v1/{self.org}/{op}", json.dumps(give).encode(), headers)
        try:
            with urllib.request.urlopen(request, timeout=90) as answer:
                return json.load(answer)["output"]
        except urllib.error.HTTPError as e:
            # What was sent is not repeated, because it can be a key.
            sys.exit(f"{op} was refused: {json.load(e).get('message')}")


def hashed(secret: str) -> str:
    return hashlib.sha256(secret.encode()).hexdigest()


def catalog(address: str, key: str, model: str) -> dict:
    """What a service says about one of its models, if it lists them with prices as OpenRouter does."""
    try:
        request = urllib.request.Request(f"{address.rstrip('/')}/models", headers={"authorization": f"Bearer {key}"})
        with urllib.request.urlopen(request, timeout=30) as answer:
            found = next((m for m in json.load(answer)["data"] if m.get("id") == model), {})
        price = found.get("pricing") or {}
        dollars = lambda name: float(price[name]) * 1e6
        costs = {"input": dollars("prompt"), "output": dollars("completion")} if price else None
        limits = found.get("top_provider") or {}
        return {"costs": costs, "context": found.get("context_length"), "output": limits.get("max_completion_tokens")}
    except (urllib.error.URLError, KeyError, ValueError, TypeError, AttributeError):
        return {}


def connect_real(p: Plumbline, key: str, address: str | None, model: str | None) -> dict:
    if not address:
        return p.use("providers.connect", kind="anthropic", key=key, uses=USES)
    if not model:
        sys.exit("Say which model with --model, as the service calls it.")
    known = catalog(address, key, model)
    if not known.get("costs"):
        print(f"{address} does not say what {model} costs, so Plumbline cannot count or limit what it spends.")
        print("Enter its prices under Agents, Models, and set a limit at the service itself.")
    one = {
        "name": model,
        "context": known.get("context") or 128_000,
        "output": min(known.get("output") or 8_000, 32_000),
        "costs": known.get("costs") or {"input": 0, "output": 0},
    }
    return p.use("providers.connect", kind="compatible", name="Real model", address=address, key=key, models=[one], uses=USES)


def connect_practice(p: Plumbline, address: str) -> dict:
    # It costs nothing, and says so.
    model = {"name": "practice", "title": "Practice model", "context": 1_000_000, "output": 32_000}
    name = "Practice model (prepared answers)"
    return p.use("providers.connect", kind="compatible", name=name, address=address, models=[model], uses=USES)


def try_it(p: Plumbline, provider: str) -> None:
    """Asks the model one question, so that a wrong key shows before anyone relies on it."""
    p.use("providers.try", provider=provider)
    for _ in range(240):
        now = next(x for x in p.use("providers.list")["items"] if x["id"] == provider)
        if now["tried"]["state"] == "works":
            print(f"{now['tried']['model']} answers.")
            return
        if now["tried"]["state"] == "failed":
            sys.exit(f"{now['tried']['model']} did not answer as it should. {now['trouble']}")
        time.sleep(0.5)
    sys.exit("The model did not answer within two minutes.")


def fill(p: Plumbline) -> dict:
    """A team with a shop, a channel, tickets, and agents that work for it."""
    p.use("access.create_team", name="Tea", handle="tea")
    repo = p.use("code.create", name="tea-cart", description="Sells tea")["id"]
    kept = ["README.md", "index.html", "src/cart.js", "test/cart.test.js"]
    files = {path: (SHOP / path).read_text() for path in kept}
    files["README.md"] = "# Tea shop\n\nOne page with a cart. `node --test` runs the tests.\n"
    files["AGENTS.md"] = "Prices are in cents. Rules about money are in `src/cart.js`, and each has a test in `test/`.\n"
    files["package.json"] = '{ "name": "tea-shop", "private": true, "type": "module" }\n'
    files[".forge/workflows/check.toml"] = CHECK
    changes = [{"do": "add", "path": path, "text": text} for path, text in files.items()]
    p.use("code.edit", repo=repo, message="Open the tea shop", changes=changes)
    channel = p.use("chat.create_channel", name="shop-bugs", purpose="Tell us what does not work", teams=["tea"])["id"]
    ticket = p.use(
        "tickets.create",
        team="tea",
        title="Say how many teas are in the cart",
        description="Customers with many teas lose count. The heading of the cart should say how many teas are in it.",
        type="feature",
        priority=2,
        criteria=["Two green teas and one black tea count as three."],
    )["id"]
    p.use("tickets.create", team="tea", title="Let customers pay by card", type="feature", priority=3)
    p.use("tickets.create", team="tea", title="The tea cart is hard to use on a small phone", type="bug", priority=2)
    p.use("budgets.set", budget="org", dollars=DOLLARS, days=30)
    places = {"team": "team:tea", "repo": f"repo:{repo}", "channel": f"channel:{channel}"}
    made = {}
    for name in ["chat-bug", "ticket-to-pull", "review-pull", "goal-to-tickets"]:
        added = p.use("agents.add_ready_made", ready_made=name, turn_on=True, **places)
        for agent in added["agents"]:
            now = p.use("agents.get", agent=agent["id"])
            made[now["member"]["name"]] = agent["id"]
            if agent["definition"].get("hands") and "[machine]" not in now["text"]:
                # The tests of the shop need Node. Agents that run commands got it from what is in the repository.
                text = f'{now["text"].rstrip()}\n\n[machine]\nimage = "{IMAGE}"\n'
                p.use("agents.save", agent=agent["id"], text=text)
    return {"repo": repo, "channel": channel, "ticket": ticket, "agents": made}


def check(p: Plumbline, minutes: int) -> None:
    """Reports the bug, and waits for a pull request that closes a ticket and passes its test."""
    channel = next(c for c in p.use("chat.channels")["items"] if c["name"] == "shop-bugs")["id"]
    mechanic = next(a["member"] for a in p.use("agents.list")["items"] if a["member"]["name"] == "Mechanic")["id"]
    p.use("chat.post", conversation=f"channel:{channel}", text=f"@member:{mechanic} {REPORT}")
    print("The bug is reported. Waiting for a pull request.", flush=True)
    end, wrong = time.time() + minutes * 60, "no pull request was opened"
    while time.time() < end:
        for listed in p.use("pulls.list", repo="tea-cart")["items"]:
            pull = p.use("pulls.get", pull=listed["pull"]["id"])["pull"]
            checks = p.use("checks.list", repo="tea-cart", commit=pull["head"])["checks"]
            passed = [c for c in checks if c["name"] == "test" and c["state"] == "passed"]
            if pull["closes"] and passed:
                print(f'"{pull["title"]}" closes a ticket and passes its test: {p.url}/{p.org}/pulls/{pull["id"]}')
                return
            wrong = f"pull request {pull['id']} closes {pull['closes'] or 'no ticket'}, and its checks are {checks}"
        time.sleep(3)
    sys.exit(f"After {minutes} minutes, {wrong}.")


def compose(*args: str, quiet: bool = False, **more: str) -> str:
    env = os.environ | more
    known = dict(line.split("=", 1) for line in STATE.read_text().splitlines()) if STATE.exists() else {}
    command = ["docker", "compose", "-f", str(TOP / "deploy/demo.yaml")]
    # Such as other registries, where Docker Hub cannot be reached.
    command += ["-f", env["DEMO_MORE"]] if env.get("DEMO_MORE") else []
    try:
        out = subprocess.PIPE if quiet else None
        done = subprocess.run([*command, *args], env=env | known | {"DEMO_PORT": PORT}, stdout=out, text=True)
    except FileNotFoundError:
        sys.exit("This needs Docker. Install it from https://docs.docker.com/get-docker and start it again.")
    if done.returncode:
        sys.exit(f"docker compose {' '.join(args)} failed.")
    return done.stdout or ""


def logs() -> str:
    return compose("logs", "--no-log-prefix", "server", quiet=True)


def answers() -> bool:
    try:
        with urllib.request.urlopen(f"{URL}/health", timeout=5) as r:
            return r.status == 200
    except (urllib.error.URLError, ConnectionError, TimeoutError):
        return False


def start(real: bool, address: str | None, model: str | None) -> None:
    key = ""
    if real:
        key = os.environ.get("MODEL_KEY") or getpass.getpass("API key (it is not shown): ").strip()
        if not key:
            sys.exit("There is no key, so nothing was started.")
    if STATE.exists():
        if real:
            sys.exit(f"The demo is there already. Start it without --real, and enter the key at {URL}/tea-house/agents/models. Or remove it first.")
        compose("--profile", "work", "up", "--detach", "--build")
        print(f"\nIt goes on where you left it: {URL}")
        return
    if answers():
        sys.exit(f"Something else answers at {URL} already. Choose another port with DEMO_PORT. If it is a demo that did not get ready, run scripts/demo.py remove first.")
    compose("--profile", "work", "build")
    compose("up", "--detach", "--no-build", "database", "server", "practice")
    for _ in range(120):
        if answers():
            break
        time.sleep(1)
    else:
        sys.exit("The server did not start. docker compose -f deploy/demo.yaml logs server says why.")
    p = Plumbline(URL, "tea-house", sign_up(URL, "Tea house", "tea-house", logs))
    provider = connect_real(p, key, address, model) if real else connect_practice(p, "http://practice:9100/v1")
    made = fill(p)
    secret = secrets.token_hex(32)
    machine = p.use("machines.add", place="org", name="This computer", hash=hashed(secret))["id"]
    STATE.touch(mode=0o600)
    STATE.write_text(f"DEMO_MACHINE={machine}\nRUNNER_KEY={secret}\n")
    compose("--profile", "work", "up", "--detach", "--no-build", "runner")
    invitation = secrets.token_hex(32)
    p.use("access.invite", hash=hashed(invitation), role="owner")
    try_it(p, provider["id"])
    print(f"\nPlumbline is ready. Open this link to join as an owner:\n\n  {URL}/join/tea-house#{invitation}\n")
    print("It asks for an email address. No mail is sent: the code appears here. Any address works.", flush=True)
    code = wait_for_code()
    if code:
        print(f"\nYour code is {code}.", flush=True)
        join_team(p)
    print(to_try(f"{URL}/tea-house", made))
    if not real:
        print("For anything else, the practice model says that it has no answer. To use a real model, enter its key at")
        print(f"{URL}/tea-house/agents/models and disconnect the practice model there.")


def join_team(p: Plumbline) -> None:
    """Puts whoever joins into the team, so that they find its channel and its tickets."""
    for _ in range(300):
        for m in p.use("access.members")["items"]:
            if m["kind"] == "person" and m["name"] != "Owner":
                p.use("access.add_to_team", team="tea", member=m["id"])
                return
        time.sleep(1)


def wait_for_code() -> str | None:
    """The code that the server prints instead of sending it, to whoever joins next."""
    codes = lambda: re.findall(r"--- Mail to (?!owner@example\.com)[^\n]*?\b(\d{6})\b", logs())
    before = len(codes())
    try:
        for _ in range(900):
            now = codes()
            if len(now) > before:
                return now[-1]
            time.sleep(1)
    except KeyboardInterrupt:
        pass
    print("To see a code later: docker compose -f deploy/demo.yaml logs server")
    return None


def main() -> None:
    a = argparse.ArgumentParser(usage=__doc__, add_help=False)
    a.add_argument("what", nargs="?", default="start", choices=["start", "stop", "remove", "fill", "check"])
    for name in ["--address", "--model", "--url", "--org", "--token", "--practice"]:
        a.add_argument(name)
    a.add_argument("--real", action="store_true")
    a.add_argument("--minutes", type=int, default=20)
    a.add_argument("--help", "-h", action="store_true")
    i = a.parse_args()
    if i.help:
        print(__doc__)
    elif i.what == "start":
        start(i.real, i.address, i.model)
    elif i.what == "stop":
        compose("--profile", "work", "stop")
    elif i.what == "remove":
        compose("--profile", "work", "down", "--volumes")
        STATE.unlink(missing_ok=True)
    elif not (i.url and i.org and i.token):
        sys.exit("Name the Plumbline with --url, --org and --token.")
    elif i.what == "check":
        check(Plumbline(i.url, i.org, i.token), i.minutes)
    else:
        p = Plumbline(i.url, i.org, i.token)
        key = os.environ.get("MODEL_KEY", "")
        if i.practice:
            provider = connect_practice(p, i.practice)
        elif key:
            provider = connect_real(p, key, i.address, i.model)
        else:
            sys.exit("Give the address of the practice model with --practice, or a key as MODEL_KEY.")
        try_it(p, provider["id"])
        print(json.dumps(fill(p) | {"provider": provider["id"]}))


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit("\nStopped. If the demo was not ready yet, run scripts/demo.py remove before you start it again.")
