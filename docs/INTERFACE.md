# The interface

For everyone who builds a screen. The parts are in `web/src/ui`, and `web/src/areas/tickets` is a complete example. Areas are made from these parts, so that ten people building ten areas make one product (NAV-1).

## What it should feel like

A plumb line is the simplest instrument for checking that something is true: a weight, a string, and no opinion. The interface works the same way.

**Quiet until something matters.** Plaster and graphite, hairlines, no boxes around boxes. A screen with nothing wrong on it has almost no color on it. So when something is wrong, you see it before you read it.

**The line.** The page of every object hangs on one vertical line, from its title to the end of its discussion. Sections are points on it. In a list the line snaps to the row you are on. Use the line for things that belong to one object in order: evidence, steps, history. Do not use it as decoration.

**The mark swings when the product is not current.** The plumb bob in the corner hangs still while the page is live, swings while the connection is gone, and comes to rest when it is back.

**Fast.** An action shows that it was received at once. Lists are dense, everything answers to a key, and nothing is animated that you would have to wait for.

## Language

All of it is in `web/src/ui/tokens.css`, by name. The check fails on raw colors and on text sizes in pixels. All styles are loaded together, so it also fails when a selector of an area has no class in it that is only that area's. It would change other areas too.

| | |
|---|---|
| **Color** | `--text`, `--muted`, `--line`, `--edge` on `--bg`, `--surface`, `--raised`, `--sunk`. One color of our own, `--chalk`, the blue of a snapped chalk line. It means *where you are* and *what is alive now*: focus, selection, the open tab, a run in progress. It is never decoration and never a button. |
| **States** | `--good`, `--warn`, `--bad`, each with a `-soft` background. They only ever mean a state, and always come with a shape and a word (`StatusMark`, `Tag`). |
| **Main action** | Ink, not color: `primary`. One on a page. |
| **Type** | Instrument Sans. Titles are set a little narrow (`font-stretch`), like lettering on a drawing. JetBrains Mono for what a machine named: identifiers, paths, commits, output. Sizes: `--tiny`, `--small`, `--body`, `--large`, `--title`. If you need a sixth, the page has too many levels. |
| **Space** | `--s1` to `--s7`. Close together means belongs together. Separate with space first, then a hairline, and with a box only for something that can be picked up and moved. |
| **Density** | Rows are 38 px and controls 30 px with a mouse, 52 and 44 with a finger. Use `--row` and `--control`, and that happens by itself. |
| **Motion** | `--quick` for a change of color, `--settle` for something that arrives. Only to show where a thing came from or that it changed. Always inside `prefers-reduced-motion: no-preference`. |
| **People and agents** | People are round and agents are square, everywhere (`Avatar`, `Who`). |
| **Icons** | `lucide-react`, 16 px, beside a word. Alone only in an `icon-button` with a label. |

**Strength is solidity, not color.** Where evidence strength is drawn, stronger is more solid: full, hatched, outlined, dashed. Green would say "good", and a strong proof that a claim is false is not good.

## Every view has five more states

`<Loaded read={read}>` gives loading, error, offline and no access. You write the empty one, as a `Notice`: what would be here, and what to do so that something is. "Nothing here" alone is not finished.

## Adding an area

An area describes itself in `area.tsx` and is one line in `web/src/areas.ts`. The menu, `g` and its key, the command menu, links from other areas, and permanent addresses follow from that.

```tsx
export const tickets: Area = {
  path: "tickets", name: t("Tickets"), icon: CircleDot, key: "t",
  page: lazy(() => import("./Tickets").then((m) => ({ default: m.Tickets }))),
  kinds: [{
    kind: "ticket",                       // as in events: ticket:k3f9
    name: t("Ticket"), icon: CircleDot,
    to: (id) => `/tickets/t/${id}`,
    written: /#([0-9a-z]{5,12})\b/,       // how people type it
    look: async (id) => …,                // title and state, for links to it
    find: async (text) => …,              // for the command menu
  }],
  connected: async (subject) => …,        // what you know about anyone's object
};
```

`area.tsx` is loaded with the first page, so keep it small. `page` is loaded when someone goes there, so large libraries belong behind it.

- **`kinds`** makes your objects known everywhere. `ticket:k3f9` in any text becomes a link with its title and state, and `/acme/at/ticket:k3f9` is its permanent address.
- **`connected`** is how a ticket shows its pull request although neither area knows the other. You are asked about any object, and answer with what you link to it: `[{ how: t("Fixed by"), subject: "pull:12" }]`. It appears at the side of that object's page.
- **`discussion`** is given once, by chat, and appears on every object page.

### Which place it belongs to

A person directs agents and judges results, so the menu shows few places and not every area: Now, Work, Agents, and Talk. `web/src/places.ts` says what each opens on and holds. A new area appears by itself on the page More, under its place or under "Set up once". Before adding anything to a main screen, ask:

- Can only a person do it? Then it comes to them, on Now.
- Can an agent do it? Then show the result, and not the tool.
- Does it answer a doubt about something on screen? Then it opens from that thing: first why it is right, then how that is known, then exactly what happened.

## Building a page

| For | Use |
|---|---|
| A list, settings, a board | `Page` with `title`, `actions`, `tabs` |
| One object | `ObjectPage`. State under the title, actions at the top end, facts at the side, conversation at the bottom. Every area, always there. |
| Reading | `useRead(op, input)` in a `Loaded`. It stays current by itself. |
| One action | `Act`. It has the operation's name and key, is in the command menu, shows refusals, and can be copied as an MCP request. |
| An action that needs input | `FormButton`, or `Form` on a page, with `TextField`, `SelectField`, `CheckField`, `Picker` |
| Text people wrote | `Said`. Markdown, references, any script. Never put it on the page raw. |
| A name, a time, a link to an object | `Who`, `Time`, `Reference`, and `Commit` for a commit by its short id. For who did or wrote something, keep `tx.actor().author()` in the record and show it with `By`. It names the program that acted for a person, so that it never passes for them (ACC-11), and who answers for an agent (ACC-5). |
| Who can reach a place: a repository, team, project, channel | `PlaceAccess`, with `LevelSelect` where only a level is chosen |
| Something to copy: a command, an address, a secret shown once | `Copyable`. Make the secret with `useSecret`, and send only its hash. |
| A part of an object: comment, evidence item, log line | `Anchored`, which gives it an address |
| Lists | `Rows` and `Row`. J, K, arrows and Enter work. `More` for the next page. |

If you need a part that is not here and another area could need it too, add it to `web/src/ui`.

### Taking things back

An operation marked `DESTRUCTIVE` asks first: it shows what the server says would happen and that it cannot be undone. If it can be, give `undo`, and it happens at once with 30 seconds to take it back (QUAL-11). A `Form` for one says so above its button.

### Two people, one object

Tell `Form` what it edits: `editing="ticket:k3f9"`, the subject of the events that change it. Nothing is needed from the server. Give each field its saved value as `defaultValue`. If someone else changes the object meanwhile, their changes to other fields appear in the open form by themselves. Where both changed the same field, the person sees the other text and chooses. Without `editing`, the last to save wins silently, which QUAL-10 does not allow.

### Keys

The verb in an operation's name gives its key and the first word of its title: `create` is C and "New", `edit` and `update` are E and "Edit", `comment` and `reply` are R, `claim` is I, `approve` is P. The list is `web/src/ui/verbs.ts`, and the check holds operation titles to it. Your own keys: `useCommand`.

## Words

Every text goes through `t("…")`, `plural(n, …)`, or `rich("…", …)` for text with links in it. English is the key, so just write the sentence. Fill in names with braces, never by joining strings: `t("Held by {name}", { name })`.

- Words from section 4 of PRODUCT.md, always the same one. The check knows the usual wrong ones.
- A button says what it does. The message afterwards uses the same word.
- An error says what is so, why, and what to do. It does not apologize.
- Sentence case. No exclamation marks and no dots at the end of what is still going on.

`node web/check/text.ts` finds text that skips `t`, words we do not use, raw colors, and styles that break from right to left (`left`, `margin-right`: use `inline-start` and `inline-end`). Set the language to `en-XA` or `ar-XB` in `localStorage.prefs` to see what is not translated, or the whole product from right to left.

## What is checked for you

`web/e2e/every-view.spec.ts` follows every link in the product and checks each view it finds, so your screens are included the day you add them:

- WCAG 2.2 AA as far as a program can tell, in light, dark, and on a phone
- everything reached with Tab, with focus showing
- no scrolling sideways at 390 and 320 pixels
- loading, offline, error, and no access, and no crash when any one read fails
- what a new organization sees
- text that is not translated, and the layout from right to left
- the engines of Firefox and Safari, and an iPhone

So leave content in your area at the end of your script in `web/e2e`: a view nobody can reach is a view nobody checked. `VIEWS=pulls scripts/e2e.sh --project="every view"` checks the views of one area. A crash names the page and the read that caused it.
