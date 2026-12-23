<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: account

Everything that can be done with account. [The guide](../guide/account.md) explains how it fits together.

## Stop recovery

Stops someone who has only your email address from getting your account.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_cancel_recovery` |
| Command line | `plumbline account cancel-recovery` |
| API | `POST /api/v1/ORGANIZATION/account.cancel_recovery` |

```sh
plumbline account cancel-recovery   # refused, as nobody is recovering this account
```

## New organization

Creates an organization, with you as its owner. It is among your organizations a moment later.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_create_organization` |
| Command line | `plumbline account create-organization` |
| API | `POST /api/v1/ORGANIZATION/account.create_organization` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `handle` | text | Short lower-case name used in addresses, such as `acme`. Cannot be changed. |

```sh
plumbline account create-organization "Harbour Lights" harbour
```

## Delete your account

Takes you out of every organization and deletes your account. What you wrote and made stays, under a neutral name.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_delete` |
| Command line | `plumbline account delete` |
| API | `POST /api/v1/ORGANIZATION/account.delete` |

```sh
plumbline account delete   # refused
```

## Signed-in devices

Where you are signed in, and when each was last used. Programs with an access token are listed with the tokens of each organization.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_devices` |
| Command line | `plumbline account devices` |
| API | `POST /api/v1/ORGANIZATION/account.devices` |

```sh
plumbline account devices
```

## Edit your name

Changes the name new organizations know you by. Your name in an organization you are in is changed there.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_edit` |
| Command line | `plumbline account edit` |
| API | `POST /api/v1/ORGANIZATION/account.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |

```sh
plumbline account edit "Sam Rivera"
```

## Join organization

Accepts an invitation. The organization is among yours a moment later, or says there why not.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_join` |
| Command line | `plumbline account join` |
| API | `POST /api/v1/ORGANIZATION/account.join` |

It takes:

| Field | Value | |
|---|---|---|
| `org` | text |  |
| `secret` | text | Optional. The secret in the link you were given. |
| `invitation` | text | Optional. The invitation you were sent by email. It is for one of your own addresses. |

```sh
plumbline account join green --secret 5f1c0b7e9a
```

## Your account

Your name, addresses, and ways to sign in, in every organization.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_me` |
| Command line | `plumbline account me` |
| API | `POST /api/v1/ORGANIZATION/account.me` |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `emails` | list of text |  |
| `passkeys` | list of {id, name, created, last_used} |  |
| `password` | yes or no |  |
| `recovery_code` | yes or no |  |
| `recovering` | number | Optional. Someone who has only the email address gets the account at this time, unless you stop it. |
| `made_by` | text | Optional. The organization whose single sign-on made this account. |
| `deletion` | started\|{needs_owner} | Optional. |

```sh
plumbline account me
```

## Your organizations

The organizations you are in, and those you are creating or joining.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_organizations` |
| Command line | `plumbline account organizations` |
| API | `POST /api/v1/ORGANIZATION/account.organizations` |

It answers:

| Field | Value | |
|---|---|---|
| `organizations` | list of {org, name, member} |  |
| `waiting` | list of {org, refused} | Those you are creating or joining. |

```sh
plumbline account organizations
```

## Remove email address

Takes an address off your account. One has to stay, for getting the account back.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_remove_email` |
| Command line | `plumbline account remove-email` |
| API | `POST /api/v1/ORGANIZATION/account.remove_email` |

It takes:

| Field | Value | |
|---|---|---|
| `email` | text |  |

```sh
plumbline account remove-email old@example.com   # refused
```

## Remove passkey

Stops a passkey from signing you in.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_remove_passkey` |
| Command line | `plumbline account remove-passkey` |
| API | `POST /api/v1/ORGANIZATION/account.remove_passkey` |

It takes:

| Field | Value | |
|---|---|---|
| `passkey` | text |  |

```sh
plumbline account remove-passkey PASSKEY   # refused
```

## Remove password

Stops your password from signing you in.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_remove_password` |
| Command line | `plumbline account remove-password` |
| API | `POST /api/v1/ORGANIZATION/account.remove_password` |

```sh
plumbline account remove-password   # refused
```

## Get a new recovery code

Replaces the code that gives you your account back if you lose every other way in.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_set_recovery_code` |
| Command line | `plumbline account set-recovery-code` |
| API | `POST /api/v1/ORGANIZATION/account.set_recovery_code` |

It takes:

| Field | Value | |
|---|---|---|
| `hash` | text | SHA-256, in lower-case hexadecimal, of a random code of at least 80 bits. Whoever makes it keeps it. Plumbline never sees it. |

```sh
plumbline account set-recovery-code $HASH   # refused
```

## Sign out

Signs out one device, or every other device, at once.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `account_sign_out` |
| Command line | `plumbline account sign-out` |
| API | `POST /api/v1/ORGANIZATION/account.sign_out` |

It takes:

| Field | Value | |
|---|---|---|
| `device` | text | Optional. One of your devices. All but the one you ask from, if left out. |

```sh
plumbline account sign-out
```
