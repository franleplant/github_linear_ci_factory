# Model providers

Agents that Plumbline runs think with a model from a provider that your organization chooses, with your own key. A provider receives only what the parts of Plumbline send that your organization turned on. Plumbline itself trains no model with your content. What a provider does with what it receives is between you and them.

## Connect one

For the Claude API, give a key from the Claude Console. It is sealed, and nobody can read it back.

```sh
CLAUDE=$(plumbline providers connect anthropic --name "Claude" --key an-api-key --only id)
```

A service of your own works too, if it speaks the chat completions protocol. Say where it is, and which models it has.

```sh
OWN=$(plumbline providers connect compatible --name "Our own" --address https://models.example.com/v1 --models '[{"name": "house-model", "title": "House model", "context": 128000, "output": 8000}]' --only id)
```

## Choose what may use it

Five parts of Plumbline can use a model: agents, drafts of workflows and agents, answers to questions, suggested actions, and retellings of what agents wrote to each other. Each sends nothing until someone who manages the organization turns it on. On screen you choose when you connect the first provider. Elsewhere, only agents are on until you say more.

```sh
plumbline providers uses
plumbline providers set-use answers --on
plumbline providers set-use answers --on=false
```

The first command says what each part sends and to which provider. Turning one off also stops requests that are on their way.

## Try one

This asks it one short question, so that a wrong key, address or name shows at once, and a model that cannot use tools. On screen it happens by itself when you connect one.

```sh
plumbline providers try $OWN
```

## See them

```sh
plumbline providers list
```

It says which models each has and what they cost, and what went wrong last if one does not answer. When two have the same model, the one connected first is used.

## When one does not answer

Work does not fail then. An agent tries again, then its fallback, and after that its run pauses. One of the runs that wait tries again now and then, after a minute at first and every 15 minutes later. As soon as one gets an answer, or you change the key or the address, all of them go on by themselves. Nobody has to give the work out again.

Those who manage the organization are told once: at once if the key is refused, and after five minutes if the service is only busy. In the inbox, everyone whose work waits has one line for all of it. A run waits for as long as it takes, unless someone stops it. If something else pauses it too, such as an emergency stop, it goes on once both are over, and a pause by hand has its usual time limit.

A step that may fail does not wait, because its workflow goes on without it, and neither does a test run.

## Change or disconnect one

Leave the key out to keep the one there is.

```sh
plumbline providers connect compatible --provider $OWN --name "House models"
```

A new key replaces the one before only once the provider has accepted it. If it is refused, the one before is used again in the same moment, and those who manage the organization have a line about it in the inbox. Say when a key ends, as a time in milliseconds, and they hear of that some days before. 0 stands for one that does not end.

```sh
plumbline providers used-by $CLAUDE
plumbline providers connect anthropic --provider $CLAUDE --key another-api-key --key-ends 4102444800000
plumbline providers disconnect $OWN
```

Agents that name no model use the first one that was connected. Agents that used a model it had go on with their fallback. Without one, they stop and say what is missing.

## Without a key

`practice` is a program that comes with the source. It answers like a provider, but with answers that were written beforehand, for a few tasks. For anything else it says that it has none. Use it for tests and demos: `cargo run -p practice -- serve`, and connect `http://127.0.0.1:9100/v1` with the model `practice`. The server needs `REACH_INSIDE=127.0.0.1`. `scripts/demo.py` starts a whole Plumbline that uses it.
