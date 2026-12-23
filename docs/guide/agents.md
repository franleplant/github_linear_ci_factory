# Agents

Agents are members of the organization. They have names, access, and a person who answers for them.

[Connect an agent](connect.md) shows how one signs in. [Members, teams, and access](access.md) shows how to add one and decide what it may do.

An agent can also work inside Plumbline, started by [a workflow](workflows.md). The rest of this page is about those.

## Describe one

An agent is described in a text: what it is for, what it may use and where, its limits, and how it should work.

```toml
# triage.toml
name = "Triage"
about = "Sorts new tickets"
tools = ["tickets.*"]
may = { write = ["team:core"] }
limits = { dollars = 0.5, dollars_a_month = 40 }
instructions = """
Read the ticket and look for others about the same thing.
Say what you found in one short paragraph.
"""
```

```sh
plumbline agents check --text - < triage.toml
TRIAGE=$(plumbline agents save --text - --only agent.id < triage.toml)
plumbline agents list
```

`tools` names single operations such as `tickets.get`, or a whole area. `may` names the places it can `read`, `write` or `manage`. You answer for an agent that you create, and it can never do more than you can. Which models there are is up to the [providers](providers.md) your organization connected.

## Change one

Save the text again with the agent's identifier. Every version is kept, with who saved it.

```sh
plumbline agents save --agent $TRIAGE --text - < triage.toml
plumbline agents versions $TRIAGE
plumbline agents get $TRIAGE --version 1
```

## Stop all of them at once

If agents do something they should not, stop them first and find out why afterwards. Every run with an agent in that place pauses where it is, and no new one starts. Nothing is thrown away.

```sh
plumbline agents stop-all team:core
```

Use `org` in place of the team to stop them everywhere.

## Let them work again

Paused runs stay paused until you continue them one by one, or all with `--resume`. Only a person can do this.

```sh
plumbline agents lift-stop team:core --resume
```
