# Outgoing web requests

Plumbline can tell another service what happens, as a signed web request for each event.

## Set up an address

```sh
SITE=$(plumbline outgoing create "Our site" https://example.com/plumbline --kinds ticket.closed --kinds team. --only id)
plumbline outgoing list
plumbline outgoing address $SITE
```

Leave out `--kinds` to get everything, or add `--place team:core` for one team only. You need manage access to the place. An address is sent only what the person who set it up can see, and nothing more once they lose access.

See whether a request arrives:

```sh
TEST=$(plumbline outgoing try $SITE --only id)
plumbline outgoing delivery $TEST
```

Plumbline sends to `https` addresses on the open internet. Whoever runs a server of their own can also allow private networks, by starting it with `ALLOW_PRIVATE_ADDRESSES=1`. If your network looks into what leaves it with a certificate of its own, name that certificate in `SSL_CERT_FILE`.

## What arrives

```text
POST /plumbline
webhook-id: 7f3k2m9q0wxz
webhook-timestamp: 1800000000
webhook-signature: v1a,K5oZ...
Content-Type: application/json

{"type": "ticket.closed", "timestamp": 1800000000000, "data": {"organization": "acme", "seq": 812, "subject": "ticket:k3f9", "place": "team:core", "by": "m4n8", "route": "mcp", "untrusted": false, "event": {}}}
```

It says what happened and to what, and not what people wrote. Ask for the object to read more. `event` is described for each kind in [the reference of events](../reference/events.md).

Answer with any status from 200 to 299 within 15 seconds. Do longer work afterwards.

## Check that it is from Plumbline

Requests are signed by the [Standard Webhooks](https://www.standardwebhooks.com) rules with an Ed25519 key. The public half is the `public_key` of the address. There is no secret to keep.

```js
import { createPublicKey, verify } from "node:crypto";

export function isFromPlumbline(publicKey, headers, body) {
  const age = Date.now() / 1000 - Number(headers["webhook-timestamp"]);
  if (!(Math.abs(age) < 300)) return false;
  const x = Buffer.from(publicKey.replace("whpk_", ""), "base64").toString("base64url");
  const key = createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x }, format: "jwk" });
  const signed = `${headers["webhook-id"]}.${headers["webhook-timestamp"]}.${body}`;
  const signature = Buffer.from(headers["webhook-signature"].replace("v1a,", ""), "base64");
  return verify(null, Buffer.from(signed), key, signature);
}
```

Give it the body exactly as it arrived. The same request can arrive more than once, always with the same `webhook-id`, so remember those you have handled. Requests can arrive in another order than things happened. `seq` has the order.

If a key should no longer be used, make a new one:

```sh
plumbline outgoing edit $SITE --new-key
```

## When a request does not arrive

It is sent again after 5 seconds, then 1 minute, 5 minutes, half an hour, and so on for about three days. If nothing at all arrives in that time, or the address answers with status 410, Plumbline stops sending there and says so on the address.

Every request is kept with each attempt. Send one again, without waiting for its next attempt, or all that failed:

```sh
plumbline outgoing deliveries $SITE --failed
plumbline outgoing repeat $TEST
plumbline outgoing repeat-failed $SITE
```

The last one answers with [lengthy work](work.md) to follow. It is refused if nothing has failed.

## Stop

```sh
plumbline outgoing edit $SITE --active=false
plumbline outgoing remove $SITE
```
