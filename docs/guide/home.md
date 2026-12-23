# Home

Home shows what needs you now, in the order of who is held up: people first, then agents, then other work.

```sh
ME=$(plumbline access me --only id)
plumbline tickets create core "Choose a winch" --assignee $ME
plumbline home show
```

It has decisions, reviews, tickets, and changes that wait for you, and says for each who or what is held up. Below that is what the agents you answer for are doing.

Nothing on it has to be ticked off. It is worked out each time you look, so something leaves once it is done. What only happened, and needs nothing from you, is in your [inbox](inbox.md).
