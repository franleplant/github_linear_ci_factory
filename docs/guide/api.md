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

The answer has the `output`, the `events` the request caused, and `seq`, the position in the organization's history that it is about.

## Say how

| Header | What it does |
|---|---|
| `Idempotency-Key: TEXT` | Repeating the request with the same key has no further effect, and gives the first answer. |
| `Expect-Version: SUBJECT@VERSION` | Refuses if the object changed since that version, such as `ticket:k3f9@12`. |
| `Preview: true` | Says what would happen, and changes nothing. |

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
