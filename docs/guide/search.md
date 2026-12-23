# Search

One search looks through everything you can read, and finds nothing that you cannot.

## Find something

```sh
CRANE=$(plumbline tickets create core "The harbour crane sticks" --description "It stops halfway when the wind is strong." --only id)
plumbline search find --text harbour
plumbline search find --text "crane wind" --kinds ticket --open
```

Every word has to be there, or be the beginning of a word there. Words in quotes have to be there exactly. You can also look only in one place, or only for what someone made or works on. Without any words, you get the latest.

```sh
ME=$(plumbline access me --only id)
plumbline search find --place team:core --who $ME
```

Say what you are looking at, and up to five things that are directly connected to it come first, if they fit.

```sh
plumbline search find --text crane --about ticket:$CRANE
```

Messages and decisions are found too, by those who can read the conversation. A decision is found by its question, its options, and the reason for the answer.

```sh
plumbline search find --text "crane" --kinds decision --open
```

Evidence is found through what it is evidence for: look for the words of a claim, or the name of a check.

Something new is found within a minute, and nearly always at once.

## Ask a question

Ask in your own words. A model looks for the answer in what you can read, and each statement comes with its sources. What has no source is left out. If the sources do not answer the question, that is the answer.

```sh
plumbline search ask "Why does the harbour crane stick?" # refused until someone connects a model
plumbline search answer k3f9a2 # refused, because nobody asked this
plumbline search questions
```

Give what you are looking at as `--about`, and it is the first source, so you can ask about "this".

Asking gives you an `id`, and `search answer` shows the answer to it. It takes a few seconds, and says that it is still looking until then.

This needs a model that someone connected for the organization, and is paid from the budget of the organization. Without one, only search works. Only you can read your questions.
