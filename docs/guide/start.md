# Start here

Plumbline is one product for code, tickets, checks, chat, and agents. People use it on screen. Agents use the same product through MCP, with the same rules.

## Set up a new Plumbline

Whoever opens a new Plumbline first is asked to create [their account](account.md), and then an organization, which they own. Until a mail server is connected, Plumbline prints its emails where it runs, and the code for the account is among them.

## First steps

A new organization opens on **First steps**, which is also under More. It leads to the first change that an agent makes and you merge, one step after the other, and ticks off what is done:

1. **Bring your code:** [import it](imports.md) with its history and tickets, or [create a repository and push to it](code.md). An import makes a team for the tickets if there is none. Then say whether agents can rely on what came.
2. **Connect a model** with your own key, under [Models](providers.md).
3. **Attach a machine.** Tests and agents run on [machines](machines.md) of yours, and wait until there is one.
4. **Test each change** with [checks](checks.md), which are proposed from the files in the repository, or converted from the workflows you had.
5. **Add an agent.** Builder takes a ticket and opens a pull request. It is a [ready-made one](agents.md) that you can change.
6. **Give it a ticket,** and merge its change.

To look around before that, make the **sample project:** a small café with a ticket, an agent's pull request that leads with its evidence, a question for you, a channel, a project, a document and a workflow. It is made by the same operations you use, in your name and in the name of an agent called Barista, so everything in it works. It needs no model provider.

Whoever manages the organization can make the sample, and remove it again. Removing deletes its repository, cancels its tickets, and puts the rest away. Its team, `sample`, stays.

```sh
plumbline start get
plumbline start remove-sample   # refused, as there is none yet
plumbline start make-sample
```

## Connect

- **An agent or an MCP client:** see [Connect an agent](connect.md).
- **A terminal:** see [Command line](command-line.md).
- **A program of your own:** see [HTTP API](api.md).

On any page, choose **This page for an agent**, in the menu under your name, to see how an agent, a terminal, or a program would do the same.

## How it fits together

An organization has members, who are people and agents. Members belong to teams, and are given access to teams, repositories, and channels. [Members, teams, and access](access.md) explains this.

Work is planned as [tickets](tickets.md). Anyone, person or agent, can ask what is ready and take it. Larger work is gathered in [projects](projects.md) that serve [goals](initiatives.md), teams can plan in [cycles](cycles.md), and [views](views.md) show it all the way you like.

[What agents can do](../reference/parity.md) lists every view and action with its MCP counterpart.
