<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: policy

Everything that can be done with policy. [The guide](../guide/policy.md) explains how it fits together.

## Policy

What is allowed at most in the organization, a repository or a team: who can see it, what agents may do, what can be reached from it, what merges without a person, and what is asked of evidence. Each limit says where it was set.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `policy_get` |
| Command line | `plumbline policy get` |
| API | `POST /api/v1/ORGANIZATION/policy.get` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:site` or `team:core`. The whole organization, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `own` | {place, version, allows, set_by, set_at} | Optional. What was set for this place itself, if anything. |
| `above` | {place, version, allows, set_by, set_at} | Optional. What the organization set, which holds here too. Left out when you ask for the organization. |
| `holds` | list of {says, from} | What holds here, in plain words, and where each comes from. |
| `before` | list of {place, version, allows, set_by, set_at} | Earlier versions of this place's own policy, newest first. |
| `yours` | yes or no | Whether you can change it. |
| `readers_open_workbenches` | yes or no | Whether people who can only read may open workbenches here, by both together. |

```sh
plumbline policy get --place repo:$WEB
plumbline policy get
```

## Set policy

Says what is allowed at most, in the whole organization or in one repository or team. It holds at once, for what is there already too. A place cannot allow more than the organization does. Rules for branches everywhere are set with `code.set_rule`. Only a person can do this. Anyone else can propose it with `rules.propose`.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `policy_set` |
| Command line | `plumbline policy set` |
| API | `POST /api/v1/ORGANIZATION/policy.set` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:site` or `team:core`. The whole organization, if left out. |
| `allows` | {public, agents, reach, unattended, evidence, readers_open_workbenches} | All of it. What is left out is not limited by this place. |
| `reason` | text | Why, for whoever it stops. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `version` | number | Goes up by one with each change. |
| `allows` | {public, agents, reach, unattended, evidence, readers_open_workbenches} |  |
| `set_by` | {member, client, run} |  |
| `set_at` | number | Milliseconds since 1970. |

```sh
plumbline policy set --place repo:$WEB --reason "Payments are here" --allows '{"agents": {"level": "comment"}}'   # refused: person
plumbline policy set --reason "Agents propose, people decide" --allows '{"agents": {"level": "write"}, "reach": ["*.npmjs.org"], "unattended": {"allowed": true, "files": 5, "risk": "low"}, "evidence": {"first_try": true, "keep_days": 365}}'   # refused: person
```
