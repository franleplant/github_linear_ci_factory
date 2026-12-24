# HTTP API

Every operation is one request. The reference of each area lists them.

## Make a request

Send the input as JSON to `/api/v1/ORGANIZATION/OPERATION`, always with POST, and with an access token.

```text
POST /api/v1/acme/tickets.create
Authorization: Bearer YOUR_TOKEN
Content-Type: application/json

{"team": "core", "title": "Update the logo"}
```

A field that the operation does not take is refused by name, and nothing is done. So a misspelled one is never lost in silence.

The answer has the `output`, the `events` the request caused, and `seq`, the position in the organization's history that it is about.

## Say how

| Header | What it does |
|---|---|
| `Idempotency-Key: TEXT` | Repeating the request with the same key has no further effect, and gives the first answer. |
| `Expect-Version: SUBJECT@VERSION` | Refuses if the object changed since that version, such as `ticket:k3f9@12`. |
| `Preview: true` | Says what would happen, and changes nothing. |
| `Suggestion: ID` | You agree to what `search.suggest` worked out. The record says that a model suggested it. Refused if this is not exactly what was suggested. |

## When it is refused

The status says what kind of refusal it is. The body says more:

```text
{"code": "conflict", "message": "This ticket waits on other work.", "try_again": "later", "detail": {}}
```

`try_again` is one of these:

- `no`: the same request will be refused again.
- `after_a_change`: change the request as the message says.
- `later`: it can work once something else has changed.
- `with_the_same_key`: it is not known whether it happened. Repeat it with the same key to find out.

When the code is `needs_person`, there is also a `link`. Give it to a person, who sees what was asked and confirms it. Repeat the request with the same key afterwards to get the answer.

## Follow what happens

`GET /api/v1/ORGANIZATION/follow?after=SEQ` sends each event after that position as a server-sent event, and then new ones as they happen. Take `seq` from any answer, and nothing is missed in between.

## How much you can ask

Each access token and each signed-in device can make 6000 requests in a minute for as long as it likes, and 1000 at once after a pause. This covers operations, MCP, and files. Every answer says how many are left at once:

```text
RateLimit-Policy: "sign-in";q=6000;w=60;burst=1000
RateLimit: "sign-in";r=988
```

Above that, the status is 429, and `Retry-After` says how many seconds to wait. The command line program waits by itself.

One request can hold up to 4 MB. Files can be larger, at [their own address](files.md).

## A description for your tools

`GET /api/openapi.json` describes every operation in the OpenAPI format. Many tools turn that into a client for your language.

## What stays the same

Plumbline is new, and some operations are not settled yet. They can still change without notice. Their [reference](../reference/parity.md) says so, and the description marks them with `x-may-change`. For all others this holds:

The number in the address, `v1`, is the version. Within it, nothing that a program relies on is taken away without at least twelve months' notice:

- What a request can say today, it can say tomorrow.
- Every field of an answer stays, with the same kind of value.

These can be added at any time, so pass over what you do not know: new operations, new fields, new optional input, and new values where a field has one of a few.

An operation that will end is marked as deprecated in the description. Its answers carry `Deprecation`, the time since when that is so, and `Sunset`, the day it ends.
