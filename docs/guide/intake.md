# Messages from outside

People without an account can write to a team, through a public form or by email, and see what becomes of it.

## Open the form

What you send to `set-workflow` replaces all of a team's workflow, so [read it first](teams.md) if you changed it before.

```sh
plumbline teams set-workflow --team core --intake '{"introduction": "Tell us what does not work.", "form": true, "email": "help@shop.example.com"}'
plumbline intake form core
```

## Send something

No sign-in is needed. Make up a code and keep it. Only its hash is sent, and with the code you can come back later.

```sh
CODE=$(plumbline new-secret)
HASH=$(plumbline hash $CODE)
plumbline intake submit core "The page stays empty" $HASH --text "When I open the cart, I see nothing." --email ana@example.com
plumbline intake status $CODE
plumbline intake add $CODE "It works in another browser."
```

The page of the form does all of this by itself, and gives the person a link in place of a code.

## Answer

Each message is a ticket in triage until someone in the team decides on it. What was written outside is marked as such, so an agent does not take it for an instruction.

```sh
TICKET=$(plumbline tickets list --team core --only items.0.id)
plumbline intake tell $TICKET "Thank you. We found the cause, and it will work again tomorrow."
```

The person sees this under their link, and gets it by email if they left an address. They see how far the work is, and nothing about how the team works.

## Email

Whoever runs the mail server hands over what arrives for the team's address. A new message becomes a ticket. An answer to an update is added to the ticket it belongs to.

```sh
plumbline intake receive-mail help@shop.example.com ben@example.com "The invoice is wrong" "The sum has one zero too many." core
```
