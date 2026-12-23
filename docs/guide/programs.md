# Connected programs

A program such as an agent on your computer can act for you, with less access than you have, until you disconnect it.

## Connect one

Give the program the address of your organization, `https://YOUR_SERVER/mcp/YOUR_ORGANIZATION`. It opens a page here that says who is asking. You choose what it can do, where, and for how long. [Connect an agent](connect.md) shows how for the common ones.

What it does is shown as done by that program for you. It can never do more than you can.

Look closely at who is asking:

- A program with a web page of its own is shown with the website it belongs to.
- A program on your own machine can call itself anything. Allow it only if you have just started connecting it yourself.

## See and disconnect

```sh
plumbline programs list
plumbline programs list --everyone
```

Only administrators can see those of everyone. Disconnecting works at once, also for anything the program connected in turn.

```sh
plumbline programs remove 7f3k2m9q0wxz   # refused, as there is none with this identifier
```

## Decide which programs are allowed

An organization can allow only programs of certain websites. Programs that are connected and no longer allowed are disconnected at once.

```sh
plumbline programs rules
plumbline programs set-rules true --hosts claude.ai --hosts example.com
```

`example.com` stands for everything under it too. `true` or `false` says whether programs on people's own machines are allowed. Leave out `--hosts` to allow every website.

## Write a program that connects

Plumbline speaks OAuth 2.1 the way MCP uses it, so a library for MCP does all of this for you. Start at `https://YOUR_SERVER/.well-known/oauth-protected-resource/mcp/YOUR_ORGANIZATION`.

- Use the web address of a [page that describes your program](https://datatracker.ietf.org/doc/draft-ietf-oauth-client-id-metadata-document/) as its `client_id`. A program without one can register at the `registration_endpoint`.
- Ask for the scope `read`, `write`, or `manage`. The person can give less, and the answer says what they gave.
- An access token works for an hour. Each refresh token works once and brings the next. If one is used twice, the connection ends, because one of the two was copied.

The page where the person decides uses the operations below, and so can an agent that decides for itself. The program below runs on your own machine and sent these values:

```sh
plumbline programs review plumbline http://127.0.0.1:4000/ E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM S256 --scope read
CODE=$(openssl rand -hex 32)
HASH=$(printf %s $CODE | openssl dgst -sha256 -r | cut -d " " -f 1)
plumbline programs approve plumbline http://127.0.0.1:4000/ E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM S256 $HASH --caps '{"elsewhere": "read", "places": {}}'
```

The program is then sent back to its `redirect_uri` with the code, and collects its tokens within five minutes.

One with a page of its own is looked up first:

```sh
plumbline programs look-up https://agent.example.com/about.json
```
