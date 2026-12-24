<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: wish

Everything that can be done with wish. [The guide](../guide/wish.md) explains how it fits together.

## Work without a wish

Work of agents that nobody asked for, or whose ticket or goal was closed or changed since it began, so that you can stop it, redirect it, or say that you want it. It lists what is open, and what nobody asked for and merged within the last week without a person.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `wish_astray` |
| Command line | `plumbline wish astray` |
| API | `POST /api/v1/ORGANIZATION/wish.astray` |

It takes:

| Field | Value | |
|---|---|---|
| `mine` | yes or no | Optional. Only the work of agents and workflows that you, or a team of yours, answer for. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, title, by, trouble, what, because, since, merged} | What began last comes first. |
| `more` | number | How many more there are. |

```sh
plumbline wish astray --mine
plumbline wish astray
```

## Whose wish this is

Whose request a piece of work serves: a person's own words or a workflow and who answers for it, then everyone who passed it on, and the ticket and goals that it is for. It says so if nobody asked, or if what it is for was closed or changed.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `wish_show` |
| Command line | `plumbline wish show` |
| API | `POST /api/v1/ORGANIZATION/wish.show` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | The work, such as `run:9x2c`, `pull:12`, `ticket:k3f9` or `decision:7hd2`. |

It answers:

| Field | Value | |
|---|---|---|
| `end` | agent\|gone\|hidden\|workflow\|goal\|person |  |
| `steps` | list of {about, title, what, by, words, at} | From the wish to what you asked about, which is last. |
| `accountable` | {member}\|{team} | Optional. Whom to ask about it: whoever asked, or who answered for the workflow or the agent when the work began. This stays the same for a run, whoever takes over later. |
| `accountable_now` | {member}\|{team} | Optional. Who answers for the workflow or the agent now, if that is someone else. |
| `serves` | list of {about, title, over} | The tickets and goals that it is for, the nearest first, as far as you can read them. |
| `trouble` | unasked\|over\|changed | Optional. Why someone should look at it, if it is not done yet or merged without a person. |
| `because` | text | Optional. What ended or changed. |
| `cut` | yes or no | More leads here than was looked at. |

```sh
plumbline wish show ticket:$LAMP
```

## I want this

Says that you want a piece of work to go on, although nobody had asked for it, or what it was for was closed or changed. From then on it counts as your wish. Only a person can say so.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `wish_want` |
| Command line | `plumbline wish want` |
| API | `POST /api/v1/ORGANIZATION/wish.want` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | The work, such as `run:9x2c`, `pull:12`, `ticket:k3f9` or `decision:7hd2`. |

It answers:

| Field | Value | |
|---|---|---|
| `end` | agent\|gone\|hidden\|workflow\|goal\|person |  |
| `steps` | list of {about, title, what, by, words, at} | From the wish to what you asked about, which is last. |
| `accountable` | {member}\|{team} | Optional. Whom to ask about it: whoever asked, or who answered for the workflow or the agent when the work began. This stays the same for a run, whoever takes over later. |
| `accountable_now` | {member}\|{team} | Optional. Who answers for the workflow or the agent now, if that is someone else. |
| `serves` | list of {about, title, over} | The tickets and goals that it is for, the nearest first, as far as you can read them. |
| `trouble` | unasked\|over\|changed | Optional. Why someone should look at it, if it is not done yet or merged without a person. |
| `because` | text | Optional. What ended or changed. |
| `cut` | yes or no | More leads here than was looked at. |

```sh
plumbline wish want ticket:$LAMP
```
