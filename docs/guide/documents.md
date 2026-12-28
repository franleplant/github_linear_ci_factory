# Documents

A document holds what a team or project writes down together, such as a specification, next to the tickets it is about.

## Write one

It belongs to a team or a project. Everyone who can write there can write in it, at the same time. The text is Markdown.

```sh
DOC=$(plumbline documents create "Opening hours" --team core --text "We open at eight. On Sundays we are closed." --only id)
plumbline documents list --team core
plumbline documents get $DOC
```

Mention a ticket as `#k3f9a`, a pull request as `pull:12`, or a person as `@name`, and readers see its title and state as they are now. To find every document that mentions something, use `--about ticket:k3f9a`.

## Change it

Quote the passage you want to change. Only that is replaced, so you do not disturb whoever writes in another place.

```sh
plumbline documents edit --document $DOC --replace '[{"find": "at eight", "with": "at nine"}]'
plumbline documents edit --document $DOC --append "In December we open every day."
plumbline documents edit --document $DOC --title "Opening hours of the shop"
```

An editor on the screen sends each keystroke with the version it was made on. Programs that keep a copy of the text can do the same, and ask for what others wrote since:

```sh
VERSION=$(plumbline documents get $DOC --only document.version)
plumbline documents type $DOC $VERSION '[{"at": 0, "remove": 0, "insert": "Draft. "}]'
plumbline documents since $DOC $VERSION
```

## Discuss a passage

A comment stays on its words when the text around them changes.

```sh
COMMENT=$(plumbline documents comment $DOC "Also on holidays?" --quote "On Sundays we are closed." --only id)
plumbline documents reply $COMMENT "Yes, on holidays too."
plumbline documents resolve $COMMENT true
```

If a passage is work to do, make a ticket of it. The document then links to the ticket.

```sh
plumbline documents make-ticket $DOC --quote "In December we open every day."
```

## See what changed, and say what is right

Agents write and change documents too. When someone else changed a document after you read it, its page says so above the text. **See what changed** shows each place, and each can be put back by itself. If an agent changed something you began, or said is right, it is in your inbox.

Agents and programs get the same with the document: `news` has the version they had read, and who changed it since. They say themselves what they have read:

```sh
plumbline documents mark-read $DOC 3
```

Once you have read a document, **This is right** puts your name to what it says now. Readers, search and agents see that it was checked. When the text changes afterwards, it no longer counts as checked, and the page shows what is different. Only a person can say this, and an agent is refused. If a program says it for a person, as here, the page names the program, and the document does not count as checked.

```sh
VERSION=$(plumbline documents get $DOC --only document.version)
plumbline documents check $DOC $VERSION true
```

The list shows first what changed since you read it, then what people wrote or checked. What only agents wrote comes last.

## Look back

```sh
plumbline documents history $DOC
plumbline documents compare $DOC 1
plumbline documents restore $DOC 1
```

Going back is a new edit, so nothing is lost. When a document is no longer needed, put it away. Links to it still work.

```sh
plumbline documents archive $DOC true
plumbline documents list --team core --archived
```
