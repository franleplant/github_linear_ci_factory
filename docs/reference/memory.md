<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: memory

Everything that can be done with memory. [The guide](../guide/memory.md) explains how it fits together.

## Accept fact

Says that a fact that came from outside can be relied on. Until a person does this, trusted runs do not get it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `memory_accept` |
| Command line | `plumbline memory accept` |
| API | `POST /api/v1/ORGANIZATION/memory.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `fact` | text |  |

```sh
plumbline memory accept $FACT
```

## Still holds

Says that a saved fact still holds, which makes it current again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `memory_confirm` |
| Command line | `plumbline memory confirm` |
| API | `POST /api/v1/ORGANIZATION/memory.confirm` |

It takes:

| Field | Value | |
|---|---|---|
| `fact` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or repository it is about. |
| `text` | text |  |
| `source` | text | Optional. Where it was learned, such as `ticket:k3f9` or `run:12`. |
| `came_from` | list of text | Optional. The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `confirmed_at` | number | When someone last said that it still holds, or corrected it. |
| `earlier` | list of {text, by, at} | What it said before, latest first. |
| `retired` | {by, at, reason} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline memory confirm $FACT
```

## Correct fact

Changes what a saved fact says. What it said before is kept with it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `memory_correct` |
| Command line | `plumbline memory correct` |
| API | `POST /api/v1/ORGANIZATION/memory.correct` |

It takes:

| Field | Value | |
|---|---|---|
| `fact` | text |  |
| `text` | text |  |
| `source` | text | Optional. |
| `came_from` | list of text | Optional. Places the correction was learned from. They are added to those it came from before, because what it said before stays with it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or repository it is about. |
| `text` | text |  |
| `source` | text | Optional. Where it was learned, such as `ticket:k3f9` or `run:12`. |
| `came_from` | list of text | Optional. The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `confirmed_at` | number | When someone last said that it still holds, or corrected it. |
| `earlier` | list of {text, by, at} | What it said before, latest first. |
| `retired` | {by, at, reason} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline memory correct $FACT "The test database resets itself since version 2."
```

## Restore fact

Takes back that a fact was retired.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `memory_restore` |
| Command line | `plumbline memory restore` |
| API | `POST /api/v1/ORGANIZATION/memory.restore` |

It takes:

| Field | Value | |
|---|---|---|
| `fact` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or repository it is about. |
| `text` | text |  |
| `source` | text | Optional. Where it was learned, such as `ticket:k3f9` or `run:12`. |
| `came_from` | list of text | Optional. The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `confirmed_at` | number | When someone last said that it still holds, or corrected it. |
| `earlier` | list of {text, by, at} | What it said before, latest first. |
| `retired` | {by, at, reason} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline memory restore $FACT
```

## Retire fact

Says that a saved fact no longer holds. It is kept, and left out of searches and of what agents start with.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `memory_retire` |
| Command line | `plumbline memory retire` |
| API | `POST /api/v1/ORGANIZATION/memory.retire` |

It takes:

| Field | Value | |
|---|---|---|
| `fact` | text |  |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or repository it is about. |
| `text` | text |  |
| `source` | text | Optional. Where it was learned, such as `ticket:k3f9` or `run:12`. |
| `came_from` | list of text | Optional. The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `confirmed_at` | number | When someone last said that it still holds, or corrected it. |
| `earlier` | list of {text, by, at} | What it said before, latest first. |
| `retired` | {by, at, reason} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline memory retire $FACT "There is no test database any more."
```

## Remember

Saves a lasting fact about a team's or repository's work, such as "the test database must be reset by hand". Search first, and correct what is there instead of saving it twice.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `memory_save` |
| Command line | `plumbline memory save` |
| API | `POST /api/v1/ORGANIZATION/memory.save` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `team:…` or `repo:…`. |
| `text` | text |  |
| `source` | text | Optional. Where you learned it, such as `ticket:k3f9`. The run is noted by itself. |
| `came_from` | list of text | Optional. Every other place you learned it from, such as `team:…`, `repo:…` or `channel:…`. Only those who can read all of them will see it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or repository it is about. |
| `text` | text |  |
| `source` | text | Optional. Where it was learned, such as `ticket:k3f9` or `run:12`. |
| `came_from` | list of text | Optional. The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `confirmed_at` | number | When someone last said that it still holds, or corrected it. |
| `earlier` | list of {text, by, at} | What it said before, latest first. |
| `retired` | {by, at, reason} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
FACT=$(plumbline memory save team:core "The test database must be reset by hand before each run." --only id)
FACT=$(plumbline memory save team:core "The price list never changes by day" --only id)
```

## Memory

Searches the facts saved about a team or repository. Without words, the most recently confirmed ones.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `memory_search` |
| Command line | `plumbline memory search` |
| API | `POST /api/v1/ORGANIZATION/memory.search` |

It takes:

| Field | Value | |
|---|---|---|
| `places` | list of text |  |
| `text` | text | Optional. |
| `retired` | yes or no | Optional. Facts that no longer hold, instead. |
| `untrusted` | yes or no | Optional. Also those from outside that nobody accepted. A run that reads them becomes untrusted. |
| `limit` | number | Optional. 20 if left out, 200 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `facts` | list of {id, place, text, source, came_from, by, at, confirmed_at, earlier, retired, origin, untrusted} | The best match first, or the most recently confirmed first if no words were given. |
| `held_back` | number | Matches left out because they came from outside and nobody has accepted them. Reading them would make this run untrusted. Ask for them with `untrusted`. |

```sh
plumbline memory search team:core --untrusted
plumbline memory search team:core --retired
plumbline memory search team:core --text "test database"
```
