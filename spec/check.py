#!/usr/bin/env python3
"""Check the TLA+ models with TLC.

For each model this runs the correct version, which must pass, and every
broken version listed beside it, which must fail on the named property. A
broken version that passes means that the property checks nothing, so it fails
the build too.

  python3 spec/check.py            all models, the bounds used in CI
  python3 spec/check.py Tickets    one model

tla/states.json says how many states some small versions have. The reader of
TLA+ in crates/tla has to find as many, so this checks that TLC does.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIMIT = 1200  # seconds for one model, only to stop one that hangs. Other checks may run beside it.
JAR = os.environ.get("TLA2TOOLS_JAR", str(HERE / ".tools" / "tla2tools-1.7.4.jar"))

MODELS = {
    "MergeQueue": {
        "configs": [
            {"PRs": "{p1, p2, p3}", "MaxVer": "1", "Window": "2", "MaxDirect": "0", "MaxCrash": "1",
             "MaxPolicy": "1", "MaxOvertake": "0"},
            {"PRs": "{p1, p2}", "MaxVer": "2", "Window": "2", "MaxDirect": "1", "MaxCrash": "1",
             "MaxPolicy": "2", "MaxOvertake": "1"},
        ],
        "live_configs": [
            {"PRs": "{p1, p2, p3}", "MaxVer": "1", "Window": "2", "MaxDirect": "0", "MaxCrash": "0",
             "MaxPolicy": "1", "MaxOvertake": "0"},
            {"PRs": "{p1, p2}", "MaxVer": "1", "Window": "2", "MaxDirect": "1", "MaxCrash": "1",
             "MaxPolicy": "2", "MaxOvertake": "1"},
        ],
        "invariants": ["TypeOK", "LandedIsApprovedHead", "LandedOnce", "QueuedOnce", "MergedIsTrue"],
        "steps": ["OnlyTestedLands", "EvictOnlyCulprit", "BranchOnlyGrows"],
        "eventually": ["QueueDrains"],
        "bugs": {
            "testAlone": "OnlyTestedLands",
            "oldPolicy": "OnlyTestedLands",
            "decideThenWrite": "OnlyTestedLands",
            "keepQueued": "LandedIsApprovedHead",
            "confirmEarly": "LandedIsApprovedHead",
            "landAgain": "LandedOnce",
            "evictInnocent": "EvictOnlyCulprit",
            "noOvertakeLimit": "QueueDrains",
        },
        "bug_config": {"PRs": "{p1, p2}", "MaxVer": "2", "Window": "2", "MaxDirect": "1", "MaxCrash": "0",
                       "MaxPolicy": "2", "MaxOvertake": "0"},
        "bug_overrides": {"noOvertakeLimit": {"MaxVer": "1", "MaxDirect": "0", "MaxPolicy": "1", "MaxOvertake": "1"}},
    },
    "Tickets": {
        "configs": [
            {"Tickets": "{t1, t2, t3}", "Sessions": "{s1, s2}", "MaxLinks": "3", "MaxStall": "1", "MaxReopen": "0"},
            {"Tickets": "{t1, t2}", "Sessions": "{s1, s2}", "MaxLinks": "2", "MaxStall": "2", "MaxReopen": "1"},
            {"Tickets": "{t1, t2}", "Sessions": "{s1, s2}", "MaxLinks": "2", "MaxStall": "1", "MaxReopen": "0",
             "Managers": "{s2}", "MaxHand": "2"},
            {"Tickets": "{t1, t2, t3}", "Sessions": "{s1}", "MaxLinks": "2", "MaxStall": "0", "MaxReopen": "0",
             "Managers": "{}", "MaxHand": "2"},
        ],
        "live_configs": [
            {"Tickets": "{t1, t2, t3}", "Sessions": "{s1, s2}", "MaxLinks": "3", "MaxStall": "1", "MaxReopen": "0"},
            {"Tickets": "{t1, t2}", "Sessions": "{s1, s2}", "MaxLinks": "2", "MaxStall": "2", "MaxReopen": "1"},
            {"Tickets": "{t1, t2}", "Sessions": "{s1, s2}", "MaxLinks": "2", "MaxStall": "1", "MaxReopen": "0",
             "Managers": "{s2}", "MaxHand": "1"},
        ],
        "always": {"Managers": "{}", "MaxHand": "0"},
        "invariants": ["TypeOK", "NoCycles", "NeverStuck", "DoneIsNotHeld"],
        "steps": ["ClaimOnlyReady", "OnlyLiveClaimFinishes", "FinishOnlyFree"],
        "eventually": ["AllWorkFinishes"],
        "bugs": {
            "linksOnly": "NeverStuck",
            "checkThenWrite": "NoCycles",
            "claimBlocked": "ClaimOnlyReady",
            "trustSession": "OnlyLiveClaimFinishes",
            "checkNameOnly": "OnlyLiveClaimFinishes",
            "finishBlocked": "FinishOnlyFree",
            "mergeBlocked": "FinishOnlyFree",
            "anyoneCloses": "OnlyLiveClaimFinishes",
            "duplicateInACircle": "NoCycles",
        },
        "bug_config": {"Tickets": "{t1, t2}", "Sessions": "{s1, s2}", "MaxLinks": "2", "MaxStall": "1",
                       "MaxReopen": "1"},
        "bug_overrides": {"linksOnly": {"Tickets": "{t1, t2, t3}", "MaxLinks": "3", "MaxReopen": "0"},
                          "mergeBlocked": {"MaxHand": "1"}, "anyoneCloses": {"MaxHand": "1"},
                          "duplicateInACircle": {"MaxHand": "1"}},
    },
    "Workflows": {
        "configs": [
            {"Roots": "{e1}", "MaxDepth": "1", "Overlap": '"wait"', "MaxStall": "1", "MaxToggle": "1", "MaxPause": "0"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"wait"', "MaxStall": "0", "MaxToggle": "0", "MaxPause": "1"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"skip"', "MaxStall": "1", "MaxToggle": "1"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"cancelOlder"', "MaxStall": "1", "MaxToggle": "0"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"both"', "MaxStall": "1", "MaxToggle": "0"},
        ],
        "live_configs": [
            {"Roots": "{e1}", "MaxDepth": "1", "Overlap": '"wait"', "MaxStall": "1", "MaxToggle": "1"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"wait"', "MaxStall": "0", "MaxToggle": "0",
             "MaxPause": "1", "Runners": "{r1}"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"skip"', "MaxStall": "1", "MaxToggle": "0",
             "Runners": "{r1}"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"cancelOlder"', "MaxStall": "1", "MaxToggle": "0",
             "Runners": "{r1}"},
            {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"both"', "MaxStall": "0", "MaxToggle": "0",
             "Runners": "{r1}"},
        ],
        "always": {"Steps": "{1, 2}", "GateStep": "2", "Runners": "{r1, r2}", "MaxRedeliver": "1", "MaxPause": "0"},
        "invariants": ["OneOutcome", "RunsMatchOutcomes", "OffStartsNothing", "StepOnce", "OnlyLiveRunner",
                       "NoEffectAfterCancel", "ApprovalHolds", "SuccessMeansAllSteps", "OverlapHolds", "LoopsStop"],
        "steps": ["EndedStaysEnded"],
        "eventually": ["EveryEventHandled", "RunsSettle"],
        "bugs": {
            "noDedupe": "OneOutcome",
            "onWhenHandled": "OffStartsNothing",
            "silentSkip": "EveryEventHandled",
            "noStepKey": "StepOnce",
            "staleRunner": "OnlyLiveRunner",
            "effectAfterCancel": "NoEffectAfterCancel",
            "skipApproval": "ApprovalHolds",
            "ignoreOverlap": "OverlapHolds",
            "noDepthLimit": "LoopsStop",
            "noPauseLimit": "RunsSettle",
        },
        "bug_config": {"Roots": "{e1, e2}", "MaxDepth": "0", "Overlap": '"wait"', "MaxStall": "1", "MaxToggle": "1"},
        "bug_overrides": {"silentSkip": {"Overlap": '"skip"', "MaxStall": "0", "MaxToggle": "0"},
                          "noDepthLimit": {"Roots": "{e1}"}, "onWhenHandled": {"Roots": "{e1}", "MaxToggle": "2"},
                          "noPauseLimit": {"Roots": "{e1}", "MaxStall": "0", "MaxToggle": "0", "MaxPause": "1"}},
    },
    "Messages": {
        "configs": [
            {"Messages": "{m1, m2}", "Readers": "{r1, r2}", "MaxCrash": "1"},
            {"Messages": "{m1, m2, m3}", "Readers": "{r1}", "MaxCrash": "1"},
        ],
        "live_configs": [{"Messages": "{m1, m2}", "Readers": "{r1}", "MaxCrash": "1"}],
        "invariants": ["SameOrder", "NoRepeats", "SentIsKept"],
        "steps": ["NothingLost"],
        "eventually": ["SendingSettles", "AllReadersSeeIt"],
        "bugs": {
            "ackBeforeStore": "SentIsKept",
            "noKey": "NoRepeats",
            "showAnyPush": "SameOrder",
        },
        "bug_config": {"Messages": "{m1, m2}", "Readers": "{r1}", "MaxCrash": "1"},
    },
}


def config(spec, constants, bug):
    lines = [f"SPECIFICATION {spec}", "CHECK_DEADLOCK FALSE", "CONSTANTS", f'  Bug = "{bug}"']
    atoms = set()
    for name, value in constants.items():
        lines.append(f"  {name} = {value}")
        atoms |= set(re.findall(r"[a-z]\w*", re.sub(r'"[^"]*"', "", value)))
    return "\n".join(lines + [f"  {a} = {a}" for a in sorted(atoms)]) + "\n"


def run(model, constants, invariants, properties, bug="none"):
    """Return (kind, detail, states): kind is ok, violated or error."""
    lines = [config("Spec", constants, bug)]
    lines += [f"INVARIANT {i}" for i in invariants] + [f"PROPERTY {p}" for p in properties]
    with tempfile.TemporaryDirectory() as tmp:
        shutil.copy(HERE / "tla" / f"{model}.tla", tmp)
        (Path(tmp) / f"{model}.cfg").write_text("\n".join(lines) + "\n")
        cmd = (
            ["java", "-XX:+UseSerialGC", "-Xmx3g", "-Djava.io.tmpdir=" + tmp, "-cp", str(Path(JAR).resolve()), "tlc2.TLC",
             "-workers", "1", "-metadir", "states", "-lncheck", "final", "-config", f"{model}.cfg", f"{model}.tla"])
        try:
            out = subprocess.run(cmd, capture_output=True, text=True, cwd=tmp, timeout=LIMIT).stdout
        except subprocess.TimeoutExpired as slow:
            tail = (slow.stdout or b"").decode().strip().splitlines()[-1:]
            return "error", f"no result in {LIMIT}s: {tail}", "?"
    found = re.findall(r"([\d,]+) distinct states found", out)
    states = found[-1] if found else "?"
    if "No error has been found" in out:
        return "ok", "", states
    hit = re.search(r"Invariant (\w+) is violated|Action property (\w+) is violated", out)
    if hit:
        return "violated", hit[1] or hit[2], states
    if "Temporal properties were violated" in out:
        # TLC does not name the property, so broken versions check one at a time.
        return "violated", properties[0] if len(properties) == 1 else "a temporal property", states
    return "error", out[-1500:], states


def check_model(model, constants, live):
    m = MODELS[model]
    began = time.time()
    if live:
        kind, detail, states = run(model, constants, [], m["eventually"])
    else:
        kind, detail, states = run(model, constants, m["invariants"], m["steps"])
    bounds = ", ".join(f"{k}={v}" for k, v in constants.items())
    what = "it finishes" if live else "it is safe"
    line = f"{model}  {what}  {states} states  {time.time() - began:.0f}s  {bounds}"
    return kind == "ok", line + (f"\n{detail}" if detail else "")


def check_bug(model, constants, bug, prop):
    is_inv = prop in MODELS[model]["invariants"]
    kind, detail, _ = run(model, constants, [prop] if is_inv else [], [] if is_inv else [prop], bug)
    if kind == "violated" and detail == prop:
        return True, f"{model}  broken version {bug} is caught by {prop}"
    return False, f"{model}  broken version {bug} should break {prop}, got {kind} {detail}"


def check_count(model, constants, want):
    kind, detail, states = run(model, constants, [], [])
    ok = kind == "ok" and states.replace(",", "") == str(want)
    return ok, f"{model}  states.json says {want} states, TLC finds {states}  {detail}"


def main():
    jobs = []
    counted = json.loads((HERE / "tla" / "states.json").read_text())
    for model in sys.argv[1:] or list(MODELS):
        m = MODELS[model]
        always = m.get("always", {})
        jobs += [(check_model, model, {**always, **c}, False) for c in m["configs"]]
        jobs += [(check_model, model, {**always, **c}, True) for c in m.get("live_configs", m["configs"])]
        jobs += [(check_count, model, c["constants"], c["states"]) for c in counted[model]]
        for bug, prop in m["bugs"].items():
            constants = {**always, **m["bug_config"], **m.get("bug_overrides", {}).get(bug, {})}
            jobs.append((check_bug, model, constants, bug, prop))
    good = True
    with ThreadPoolExecutor(min(4, os.cpu_count() or 1)) as pool:
        for job in as_completed([pool.submit(*j) for j in jobs]):
            ok, line = job.result()
            good &= ok
            print("PASS " if ok else "FAIL ", line, flush=True)
    sys.exit(0 if good else 1)


if __name__ == "__main__":
    main()
