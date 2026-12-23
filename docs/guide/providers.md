# Model providers

Agents that Plumbline runs think with a model from a provider that your organization chooses, with your own key. A provider receives what the agents that use it read and write, and nothing else.

## Connect one

For the Claude API, give a key from the Claude Console. It is sealed, and nobody can read it back.

```sh
CLAUDE=$(plumbline providers connect anthropic --name "Claude" --key an-api-key --only id)
```

A service of your own works too, if it speaks the chat completions protocol. Say where it is, and which models it has.

```sh
OWN=$(plumbline providers connect compatible --name "Our own" --address https://models.example.com/v1 --models '[{"name": "house-model", "title": "House model", "context": 128000, "output": 8000}]' --only id)
```

## See them

```sh
plumbline providers list
```

It says which models each has and what they cost, and what went wrong last if one does not answer. When two have the same model, the one connected first is used.

## Change or disconnect one

Leave the key out to keep the one there is.

```sh
plumbline providers connect compatible --provider $OWN --name "House models"
plumbline providers disconnect $OWN
```

Agents that used a model it had go on with their fallback. Without one, they stop and say what is missing.
