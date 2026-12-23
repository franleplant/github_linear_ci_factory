# Agents

Agents are members of the organization. They have names, access, and a person who answers for them.

[Connect an agent](connect.md) shows how one signs in. [Members, teams, and access](access.md) shows how to add one and decide what it may do.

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
