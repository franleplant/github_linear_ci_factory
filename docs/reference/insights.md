<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: insights

Everything that can be done with insights. [The guide](../guide/insights.md) explains how it fits together.

## Insights

How a team's work went: pace, time in each state, age of open work, work by people and by agents, reopened work, and how a plan changed. Every number comes with the tickets it counts.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `insights_team` |
| Command line | `plumbline insights team` |
| API | `POST /api/v1/ORGANIZATION/insights.team` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `weeks` | number | Optional. 1 to 52. 12 if left out. |
| `project` | text | Optional. Only tickets that are in this project now, and how its plan changed. |
| `cycle` | text | Optional. The same for a cycle. |

It answers:

| Field | Value | |
|---|---|---|
| `weeks` | list of {from, created, finished, work, by_people, by_agents, reopened} | The oldest first. |
| `stays` | list of {category, usual, slow, tickets} |  |
| `ages` | list of {days, open} |  |
| `scope` | {since, before, added, removed, grew, shrank, now} | Optional. What came into the plan and what left it. Only for a project or cycle. |

```sh
plumbline insights team core --project $PROJECT
plumbline insights team core --weeks 4
plumbline insights team core
```
