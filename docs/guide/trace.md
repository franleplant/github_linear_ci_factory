# Trace

A trace leads from a request to what came of it: its tickets, runs, pull requests, evidence, merge, and release. If a ticket was made from a message, the trace begins there.

```sh
COAST=$(plumbline tickets create core "Ships must see the coast at night" --only id)
LAMP=$(plumbline tickets create core "Light the lamp" --parent $COAST --only id)
plumbline trace show ticket:$LAMP
```

You can start from any of them, and get what came before and after. Each step says how it stands, who did it, and when. What you cannot read is left out.

A trace ends where it runs: for each target, the first deployment that brought the change there.
