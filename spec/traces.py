#!/usr/bin/env python3
"""Export example behaviours of the TLA+ models, and replay them in the oracle.

  python3 spec/traces.py write    write spec/traces/*.jsonl
  python3 spec/traces.py check    fail if those files are out of date, or if the
                                  Lean oracle disagrees with the TLA+ models

Each line of a file is one behaviour: {"model", "constants", "steps"}. A step is
{"action": [name, arguments...], "state": {...}}, with the state after it. The
first action is "start". Sets are written as sorted lists, sequences as lists,
and functions as objects.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import check

HERE = Path(__file__).resolve().parent
OUT = HERE / "traces"
ORACLE = HERE / "lean" / ".lake" / "build" / "bin" / "oracle"
BEHAVIOURS, DEPTH, SEED = 40, 30, 20261222

CONSTANTS = {
    "Tickets": {"Tickets": "{t1, t2, t3, t4}", "Sessions": "{s1, s2, s3}", "MaxLinks": "4", "MaxStall": "2",
                "MaxReopen": "2", "Managers": "{}", "MaxHand": "0"},
    # With pull requests, managers, duplicates and removed links, for the product alone.
    "TicketsOtherWays": {"Tickets": "{t1, t2, t3, t4}", "Sessions": "{s1, s2, s3}", "MaxLinks": "4", "MaxStall": "2",
                         "MaxReopen": "2", "Managers": "{s3}", "MaxHand": "12"},
    "MergeQueue": {"PRs": "{p1, p2, p3}", "MaxVer": "2", "Window": "3", "MaxDirect": "0", "MaxCrash": "1",
                   "MaxPolicy": "2", "MaxOvertake": "0"},
    # Where the queue does what it can at once, for the product.
    "MergeQueueAtOnce": {"PRs": "{p1, p2, p3, p4}", "MaxVer": "3", "Window": "3", "MaxDirect": "1", "MaxCrash": "0",
                         "MaxPolicy": "3", "MaxOvertake": "0"},
    "Workflows": {"Roots": "{e1, e2}", "MaxDepth": "1", "Overlap": '"wait"', "MaxStall": "2", "MaxToggle": "2",
                  "MaxPause": "1", "Steps": "{1, 2}", "GateStep": "2", "Runners": "{r1, r2}", "MaxRedeliver": "2"},
    "Messages": {"Messages": "{m1, m2, m3}", "Readers": "{r1, r2}", "MaxCrash": "2"},
}

TOKEN = re.compile(r'\s*(<<|>>|\|->|:>|@@|"[^"]*"|-?\d+|\w+|[{}\[\](),])')


def parse(text):
    """Read one TLA+ value as TLC prints it."""
    tokens = TOKEN.findall(text)
    at = 0

    def take(want=None):
        nonlocal at
        token = tokens[at]
        if want and token != want:
            raise ValueError(f"expected {want}, found {token} in {text!r}")
        at += 1
        return token

    def many(end):
        items = []
        while tokens[at] != end:
            items.append(value())
            if tokens[at] == ",":
                take()
        take(end)
        return items

    def value():
        token = take()
        if token == "{":
            return sorted(many("}"), key=json.dumps)
        if token == "<<":
            return many(">>")
        if token == "[":
            record = {}
            while tokens[at] != "]":
                key = take()
                take("|->")
                record[key] = value()
                if tokens[at] == ",":
                    take()
            take("]")
            return record
        if token == "(":
            function = {}
            while True:
                key = value()
                take(":>")
                function[str(key)] = value()
                if take() == ")":
                    return function
        if token[0] == '"':
            return token[1:-1]
        if token in ("TRUE", "FALSE"):
            return token == "TRUE"
        return int(token) if re.fullmatch(r"-?\d+", token) else token

    return value()


def behaviours(name):
    constants = CONSTANTS[name]
    model = name.removesuffix("OtherWays").removesuffix("AtOnce")
    spec, depth = ("AtOnceSpec", 2 * DEPTH) if name.endswith("AtOnce") else ("TraceSpec", DEPTH)
    with tempfile.TemporaryDirectory() as tmp:
        for name in (model, f"{model}Trace"):
            shutil.copy(HERE / "tla" / f"{name}.tla", tmp)
        cfg = check.config(spec, constants, "none")
        (Path(tmp) / f"{model}Trace.cfg").write_text(cfg)
        done = subprocess.run(
            ["java", "-Djava.io.tmpdir=" + tmp, "-cp", str(Path(check.JAR).resolve()), "tlc2.TLC", "-workers", "1",
             "-simulate", f"file=trace,num={BEHAVIOURS}", "-depth", str(depth), "-seed", str(SEED),
             "-metadir", "states", f"{model}Trace.tla"], capture_output=True, text=True, cwd=tmp)
        files = sorted(Path(tmp).glob("trace_*"), key=lambda p: [int(n) for n in re.findall(r"\d+", p.name)])
        if not files:
            sys.exit(f"TLC wrote no behaviours for {model}:\n{done.stdout[-1500:]}")
        for file in files:
            steps = []
            for block in re.split(r"STATE_\d+ ==", file.read_text())[1:]:
                block = re.split(r"\n\n|\n=====", block)[0]
                state = {}
                for part in re.split(r"(?:^|\n)/\\ ", block)[1:]:
                    name, text = part.split(" = ", 1)
                    state[name] = parse(text)
                steps.append({"action": state.pop("did"), "state": state})
            yield {"model": model, "constants": constants, "steps": steps}


class Oracle:
    def __init__(self):
        self.process = subprocess.Popen([str(ORACLE)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def ask(self, op, actor="s", now=0, **fields):
        line = {"now": now, "actor": actor, "op": op, "input": {k.rstrip("_"): v for k, v in fields.items()}}
        self.process.stdin.write(json.dumps(line) + "\n")
        self.process.stdin.flush()
        reply = json.loads(self.process.stdout.readline())
        if "error" in reply:
            sys.exit(f"the oracle did not understand {line}: {reply['error']}")
        return reply


def must(ok, message, behaviour, step):
    if not ok:
        names = [s["action"] for s in behaviour["steps"][: step + 1]]
        sys.exit(f"{behaviour['model']}: Lean and TLA+ disagree: {message}\nafter {names}")


def replay_tickets(oracle, behaviour):
    oracle.ask("reset")
    names = sorted(behaviour["steps"][0]["state"]["status"])
    for t in names:
        reply = oracle.ask("ticket.create", ticket=t)
    compared = 0
    for n, step in enumerate(behaviour["steps"]):
        (name, *args), state = step["action"], step["state"]
        if name == "claim":
            reply = oracle.ask("ticket.claim", actor=args[0], ticket=args[1], lease_ms=1000)
        elif name == "finish":
            reply = oracle.ask("ticket.finish", actor=args[0], ticket=args[1], claim=args[2])
        elif name == "expire":
            # Giving a lease up leaves the same state as its running out, and leaves the other leases alone.
            reply = oracle.ask("ticket.release", ticket=args[0], claim=state["number"][args[0]])
        elif name == "reopen":
            reply = oracle.ask("ticket.reopen", ticket=args[0])
        elif name == "link":
            reply = oracle.ask("ticket.link", kind=args[0], from_=args[1], to=args[2])
        must(reply["ok"], f"Lean refuses {step['action']}: {reply}", behaviour, n)
        for x in reply["state"]:
            t = x["id"]
            holder = state["holder"][t]
            status = {"open": "not_started" if holder == "nobody" else "in_progress", "done": "done"}
            must((x["status"], x["holder"] or "nobody", x["claim"], x["ready"])
                 == (status[state["status"][t]], holder, state["number"][t], t in state["ready"]),
                 f"ticket {t} is {x}, but the model has {state}", behaviour, n)
            compared += 1
            # Every older claim is refused.
            for old in range(1, state["number"][t] + (holder == "nobody")):
                for op in ("ticket.finish", "ticket.cancel"):
                    refused = oracle.ask(op, actor="s1", ticket=t, claim=old)
                    must(not refused["ok"], f"{op} under claim {old} on {t} still works", behaviour, n)
    return compared


def replay_merge(oracle, behaviour):
    oracle.ask("reset", retries=0)
    oracle.ask("merge.require", checks=["check1"])
    # The model queues the same files as often as it likes, so that it covers every limit.
    oracle.ask("merge.limit")
    entry, compared = 0, 0
    contents = lambda c: [{"pr": x["pr"], "version": x["ver"]} for x in c]
    reply = {"ok": True, "state": {"branch": [], "queue": [], "prs": []}}
    for n, step in enumerate(behaviour["steps"]):
        (name, *args), state = step["action"], step["state"]
        if name in ("push", "withdraw", "enqueue"):
            reply = oracle.ask(f"merge.{name}", pr=args[0])
            entry += name == "enqueue"
        elif name == "approve":
            reply = oracle.ask("merge.approve", pr=args[0], version=args[1])
        elif name in ("evict", "remove"):
            reply = oracle.ask("merge.remove", pr=args[0], failed=name == "evict")
        elif name == "land":
            reply = oracle.ask("merge.land", count=args[0])
        elif name == "change_policy":
            reply = oracle.ask("merge.require", checks=[f"check{i + 1}" for i in range(args[0])])
        elif name == "finish_test":
            entry += 1
            for i in range(args[1]):
                reply = oracle.ask("merge.result", contents=contents(args[0]), check=f"check{i + 1}", pass_=args[2],
                                   entry=entry)
        must(reply["ok"], f"Lean refuses {step['action']}: {reply}", behaviour, n)
        got = reply["state"]
        must((got["branch"], got["queue"]) == (contents(state["main"]), contents(state["queue"])),
             f"Lean has {got}, but the model has {state}", behaviour, n)
        for x in got["prs"]:
            must((x["head"], x["approved"] or 0) == (state["head"][x["pr"]], state["approved"][x["pr"]]),
                 f"pull request is {x}, but the model has {state}", behaviour, n)
        compared += 1
        # What the model may not land, Lean refuses.
        for k in range(1, len(state["queue"]) + 1):
            candidate = state["main"] + state["queue"][:k]
            if [candidate, state["policy"]] not in state["passed"]:
                refused = oracle.ask("merge.land", count=k)
                must(not refused["ok"], f"Lean lands {candidate}, which was not tested", behaviour, n)
    return compared


REPLAY = {"Tickets": replay_tickets, "MergeQueue": replay_merge}


def main():
    writing = sys.argv[1:] == ["write"]
    OUT.mkdir(exist_ok=True)
    for model in CONSTANTS:
        found = list(behaviours(model))
        text = "".join(json.dumps(b, separators=(",", ":"), sort_keys=True) + "\n" for b in found)
        file = OUT / f"{model}.jsonl"
        if writing:
            file.write_text(text)
        elif not file.exists() or file.read_text() != text:
            sys.exit(f"FAIL  {file} is out of date. Run: python3 spec/traces.py write")
        steps = sum(len(b["steps"]) for b in found)
        note = ""
        if model in REPLAY:
            oracle = Oracle()
            compared = sum(REPLAY[model](oracle, b) for b in found)
            note = f", replayed in the Lean oracle with {compared} comparisons"
        print(f"PASS  {model}  {len(found)} behaviours, {steps} steps{note}")


if __name__ == "__main__":
    main()
