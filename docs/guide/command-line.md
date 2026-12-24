# Command line

One program does everything the screen and MCP can do. It asks the server what is possible, so it also knows about features newer than itself.

## Connect

```text
plumbline sign-in https://plumbline.example.com acme
```

Your browser opens, and you decide what the command line can do, where, and for how long. It stays signed in until you run `plumbline sign-out`, disconnect it under [Connected programs](programs.md), or do not use it for 60 days.

On a machine without a browser, create an access token and add `--with-token`. It asks for the token and saves it where only you can read it. In scripts, set `PLUMBLINE_URL`, `PLUMBLINE_ORG`, and `PLUMBLINE_TOKEN` instead.

## Find your way

A command is an area and an action, and `--help` explains any of them.

```sh
plumbline help
plumbline tickets
plumbline tickets create --help
```

What an action always needs can be given in order. These two are the same:

```sh
plumbline tickets create core "Update the logo"
plumbline tickets create --team core --title "Update the logo"
```

A field that is not simple text or a number is given as JSON. All fields can be given that way at once.

```sh
plumbline tickets create --input '{"team": "core", "title": "Update the favicon", "priority": 3}'
```

A dash in place of any value stands for what comes in on standard input. Use it for longer text from a file, and for anything secret, because other programs on your machine can see the words of a command.

```sh
printf %s "Three colors, no gradients." | plumbline tickets create core "Redraw the logo" --description -
```

## In scripts

Answers are laid out for people. Ask for JSON, or for one field.

```sh
plumbline --json tickets ready core
ID=$(plumbline tickets create core "Rotate the keys" --only id)
```

Give a key to a change that a script may repeat. The second time it changes nothing and gives the first answer.

```sh
plumbline tickets create core "Weekly review" --key review-week-52
plumbline tickets create core "Weekly review" --key review-week-52
```

See what a change would do, without doing it:

```sh
plumbline tickets cancel $ID "No longer wanted" --preview
```

Refuse to change something that has moved on since you read it:

```sh
VERSION=$(plumbline tickets get $ID --only version)
plumbline tickets cancel $ID "No longer wanted" --expect ticket:$ID@$VERSION
plumbline tickets reopen $ID --expect ticket:$ID@$VERSION   # refused
```

The exit code is 0 when it worked, 1 when Plumbline refused, 2 when the command was not right, and 3 when the server could not be reached.

## Without a connection

`plumbline offline start TEAM` keeps a copy of a team's tickets in the folder you are in, and `--offline` uses it. [Tickets](tickets.md) shows how.

## Move work with an agent

`plumbline send-work` lets an agent there go on with what you began with an agent on your machine, and `plumbline take-work` brings it back. [Moving work](moves.md) shows how.

## Watch what happens

`plumbline follow` prints each change as it happens. After a lost connection it goes on where it stopped.
