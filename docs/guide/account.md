# Your account

Your account is you, in every organization you are in. It holds your ways to sign in.

## Sign up and sign in

Open Plumbline, give your email address, and type the code it sends you. Then add a passkey, or a password with an authenticator app. Next time either of them signs you in.

An organization can have its own identity provider. Choose **Use single sign-on** and name the organization.

What proves that it is you can only be done by you, on screen: codes, passkeys, and passwords never go through an agent.

## See your account

```sh
plumbline account me
plumbline account organizations
plumbline account edit "Sam Rivera"
```

Your name in an organization you are already in is changed there, with [`access set-profile`](access.md).

A program that asks this with an access token sees the account of whoever the token belongs to, and can never confirm anything as that person.

## Organizations

```sh
plumbline account create-organization "Harbour Lights" harbour
```

It is among your organizations a moment later, with you as its owner. The second part is used in addresses and cannot be changed.

Someone who invites you sends an email, or gives you a link. Open it, or pass on what is in it:

```sh
plumbline account join green --secret 5f1c0b7e9a
```

An organization that is being [deleted](access.md) says until when an owner can bring it back:

```sh
plumbline account restore-organization harbour   # refused, as it is not being deleted
```

## Devices

```sh
plumbline account devices
plumbline account sign-out
```

The second line signs out every device but the one you ask from. Add `--device` for one of them. It works at once. Programs with an access token are not devices. [Members, teams, and access](access.md) shows how to stop those.

## Change how you sign in

These change who can get in as you, so each asks you to confirm on screen with your own sign-in. Asked for anywhere else, they are refused, and an agent is given a link for you.

```sh
plumbline account remove-passkey PASSKEY   # refused
plumbline account remove-password   # refused
plumbline account remove-email old@example.com   # refused
CODE=$(plumbline new-secret)
HASH=$(plumbline hash $CODE)
plumbline account set-recovery-code $HASH   # refused
```

Your last way to sign in cannot be removed.

## If you cannot sign in

Your recovery code gives you the account back at once. Without it, your email address is enough after a wait, and every device you are signed in on is told. If that was not you, stop it:

```sh
plumbline account cancel-recovery   # refused, as nobody is recovering this account
```

## Delete your account

```sh
plumbline account delete   # refused
```

It takes you out of every organization. What you wrote stays, under a neutral name. An organization that would be left without an owner needs another one first.
