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

On screen, files with these words come after everything else. In a program, look through code with `code search`.

Something new is found within a minute, and nearly always at once.

## See what is already written

Beside a question that waits for you stands what documents, tickets, messages and goals say about it, if both you and whoever asked can read it. It is found by its words, so read it before you rely on it.

```sh
Q=$(plumbline decisions ask ticket:$CRANE "May the crane lift in strong wind?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
plumbline search known decision:$Q
```

## Where a word comes from

Agents make up names and rules, and use them as if everybody knew them. This says who wrote one first, where and when, and whether any person ever did or only agents.

```sh
plumbline search origin "amber halo"
```

On screen, mark the word in any text and choose Where is this from. Find offers it too, as Where a word comes from.

It goes by what is written in tickets, notes, messages, pull requests, documents and saved facts that you can read. It does not look at code. If a text was changed later, the words can be newer than it is, and that is said beside it. What the word means is kept in [memory](memory.md).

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

## Say what you want done

Say it in your own words. A model finds the one action you mean, and Plumbline tries it as you, without changing anything.

```sh
plumbline search suggest "Close the ticket about the crane" --about ticket:$CRANE # refused until someone connects a model
plumbline search suggestion k3f9a2 # refused, because nobody asked for this
```

You see the operation, exactly what it is given, what would happen and what it touches. What it does is said by Plumbline and not by the model. Nothing changes until you carry it out yourself, and what needs a person still asks for you. If there is no such action, or you may not do it, you are told so.

To carry it out through the API, send the operation with its input and the header `Suggestion: ID`. The record then says that a model suggested it. If you change anything, it is no longer what was suggested, so leave the header out.

The model reads what you can read, and takes only your words as a wish. Text elsewhere that tells it to do something is information. It can still choose wrongly, so look at the action before you agree.
