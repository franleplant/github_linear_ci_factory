<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# What agents can do

Everything on screen has a counterpart for agents, with the same rules and the same result. This page lists each one, and is made from the product itself.

27 views and actions. 17 are on screen, and each has an MCP tool, a command, and an API request. The screen can use nothing else, so there are no gaps. The checks refuse a change that would make one.

## access

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Add member | Not on screen | `access_add_member` | `plumbline access add-member` |
| Create access token | Not on screen | `access_add_token` | `plumbline access add-token` |
| New team | tickets | `access_create_team` | `plumbline access create-team` |
| Give access | Not on screen | `access_give` | `plumbline access give` |
| Who am I | everywhere, tickets | `access_me` | `plumbline access me` |
| Members | access, everywhere | `access_members` | `plumbline access members` |
| Revoke access token | Not on screen | `access_revoke_token` | `plumbline access revoke-token` |
| Teams | tickets | `access_teams` | `plumbline access teams` |

## docs

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Documentation | help | `docs_list` | `plumbline docs list` |
| Read documentation | help | `docs_read` | `plumbline docs read` |
| Search documentation | help | `docs_search` | `plumbline docs search` |

## files

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Discard upload | Not on screen | `files_discard` | `plumbline files discard` |
| File | Not on screen | `files_get` | `plumbline files get` |
| Upload file | Not on screen | `files_put` | `plumbline files put` |

## tickets

| View or action | On screen | MCP | Command line |
|---|---|---|---|
| Cancel ticket | tickets | `tickets_cancel` | `plumbline tickets cancel` |
| Claim | tickets | `tickets_claim` | `plumbline tickets claim` |
| Claim next | Not on screen | `tickets_claim_next` | `plumbline tickets claim-next` |
| New ticket | tickets | `tickets_create` | `plumbline tickets create` |
| Finish | tickets | `tickets_finish` | `plumbline tickets finish` |
| Ticket | tickets | `tickets_get` | `plumbline tickets get` |
| Link tickets | tickets | `tickets_link` | `plumbline tickets link` |
| Tickets | tickets | `tickets_list` | `plumbline tickets list` |
| Ready work | tickets | `tickets_ready` | `plumbline tickets ready` |
| Release | tickets | `tickets_release` | `plumbline tickets release` |
| Renew hold | Not on screen | `tickets_renew` | `plumbline tickets renew` |
| Reopen | tickets | `tickets_reopen` | `plumbline tickets reopen` |
| Remove link | Not on screen | `tickets_unlink` | `plumbline tickets unlink` |

## Left to a person

An agent cannot do these. It is told what is needed and given a link for the person.

- Enter or set up a person's own sign-in: a password, passkey, or second factor.
- See the value of a new access token. Whoever creates a token makes its secret, and Plumbline never has it.
- Confirm what a policy reserves for a person.

## Addresses that are not operations

| Address | What it is | What an agent uses |
|---|---|---|
| `/mcp/{org}` | Model Context Protocol. | This is how agents reach every operation. |
| `/api/v1/{org}/follow` | What happens, as it happens, for keeping a page current. | Follow a resource with subscriptions/listen. |
| `/api/catalog` | Every operation and event. | tools/list and resources/templates/list. |
| `/files/{org}` | Takes a file of any size. | files_put for up to 2 MB. For more, this same address with the agent's access token. |
| `/files/{org}/{file}` | Gives a file, or a part of it. | files_get for up to 2 MB. For more, this same address with the agent's access token. |
| `/sign-in/{org}` | Signs a person in, in their browser. | Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request. |
| `/sign-out` | Forgets the browser's sign-in. | Nothing to do: an agent is not signed in between requests. |
