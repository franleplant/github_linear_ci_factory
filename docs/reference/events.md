<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: events

What Plumbline records as having happened. Workflows can start from any of these, clients can follow them, and web requests can carry them.

## access.given

A member or team was given a new access level to a place, higher or lower.

| Field | Value | |
|---|---|---|
| `level` | none\|read\|write\|manage |  |
| `to` | {member}\|{team} |  |


## member.added

Someone joined the organization, or an agent was created.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## team.created

A team was created.

| Field | Value | |
|---|---|---|
| `team` | text |  |


## ticket.claimed

Someone claimed a ticket and holds it.

| Field | Value | |
|---|---|---|
| `epoch` | number |  |
| `holder` | text |  |
| `ticket` | text |  |


## ticket.closed

A ticket was finished or cancelled.

| Field | Value | |
|---|---|---|
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `ticket` | text |  |


## ticket.created

A ticket was created.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.linked

A ticket was made to wait on another, or was given a parent.

| Field | Value | |
|---|---|---|
| `other` | text |  |
| `ticket` | text |  |


## ticket.released

The holder gave a ticket back.

| Field | Value | |
|---|---|---|
| `holder` | text |  |
| `ticket` | text |  |


## ticket.reopened

A finished or cancelled ticket was opened again.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.unlinked

A link between two tickets was removed.

| Field | Value | |
|---|---|---|
| `other` | text |  |
| `ticket` | text |  |


## token.added

A member created an access token.


## token.revoked

An access token was revoked.
