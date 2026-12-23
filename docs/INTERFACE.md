# The interface

For everyone who builds a screen. The parts are in `web/src/ui`, and `web/src/areas/tickets` is a complete example. Areas are made from these parts, so that ten people building ten areas make one product (NAV-1).

## What it should feel like

Nacre is what a pearl is made of: still, smooth, and lit from inside. Plumbline is made of the same thing. It should feel like nothing else people work in, and never slow them down.

**Things float.** Nothing is fastened to an edge or ruled off with lines. The menu is a sheet that floats beside the page, and on a phone a bar that floats above it. Space separates. A sheet (`--surface`) holds only what belongs together and beside something else.

**One material.** The film, the colors light makes on a shell, shows where you are and the one thing on a page that asks to be pressed. It is a material and not a color: it never carries text other than `--on-film`, never means a state, and never fills a page.

**Large and light, then small and clear.** A title leads by its size, not its weight. Everything under it is set for work: dense, plain, ink on a still ground.

**Solid means sure.** Where the strength of something is drawn, stronger is more solid, from a hollow bubble to a full pearl. What is contradicted breaks. Strength is never color: green would say "good", and a strong proof that a claim is false is not good.

**The pearl swings when the product is not current.** It hangs still in the corner while the page is live, swings while the connection is gone, and comes to rest when it is back.

**Fast.** An action shows that it was received at once. Everything answers to a key, and nothing is animated that you would have to wait for.

## Language

All of it is in `web/src/ui/tokens.css`, by name. The check fails on raw colors and on text sizes in pixels.

| | |
|---|---|
| **Color** | `--text`, `--muted`, `--line`, `--edge` on `--bg`, `--surface`, `--raised`, `--sunk`. `--film` with `--on-film`, as above, and `--pearl` for something round. Where the film has to be one color, in a focus ring or a word about what is alive now, it is `--chalk`. |
| **States** | `--good`, `--warn`, `--bad`, each with a `-soft` background. They only ever mean a state, and always come with a shape and a word (`StatusMark`, `Tag`). |
| **Main action** | Ink with a rim of film: `primary`. One on a page. |
| **Type** | Geologica. Titles are large and light. JetBrains Mono for what a machine named: identifiers, paths, commits, output. Sizes: `--tiny`, `--small`, `--body`, `--large`, `--title`. If you need a sixth, the page has too many levels. |
| **Shape** | Round. Controls are `--round`, sheets `--radius-large`, and what is inside them `--radius`. |
| **Space** | `--s1` to `--s7`. Close together means belongs together. Separate with space, and with a sheet only for something beside the page or that can be picked up. |
| **Density** | Rows are 46 px and controls 34 px with a mouse, 52 and 44 with a finger. Use `--row` and `--control`, and that happens by itself. |
| **Motion** | `--quick` for a change of color, `--settle` for something that arrives. Only to show where a thing came from or that it changed. Always inside `prefers-reduced-motion: no-preference`. |
| **People and agents** | People are round and agents are square, everywhere (`Avatar`, `Who`). |
| **Icons** | `lucide-react`, 16 px, beside a word. Alone only in an `icon-button` with a label. |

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

The first four areas are on the phone's bar. The others are under More.

## Building a page

| For | Use |
|---|---|
| A list, settings, a board | `Page` with `title`, `actions`, `tabs` |
| One object | `ObjectPage`. State under the title, actions at the top end, facts at the side, conversation at the bottom. Every area, always there. |
| An object made of parts that are more or less sure: claims, criteria, checks | `Body`, given to `ObjectPage` as `body`. The core is the object, and each part has a `solid` from 0, only said, to 1, proved. `broken` cracks and comes loose, `alive` is being worked on. It repeats what the page says in words, never adds to it, and comes to rest by itself. |
| How sure one thing is, beside words that say it | `Pearl` with `solid` from 0 to 1, or `broken`. `Pearls` for the parts of something in a list, with a `label` that says how many hold. |
| Something only a person can settle | `Need`: what kind of thing it is, who needs it, the question as a person would ask it, and the actions that settle it right there. The first action is the main one. `first` only for the one at the top. |
| The main screens | `Dock`, once, in the shell. Two places, Ask, two places. `count` only for what waits for the person. |
| Reading | `useRead(op, input)` in a `Loaded`. It stays current by itself. |
| One action | `Act`. It has the operation's name and key, is in the command menu, shows refusals, and can be copied as an MCP request. |
| An action that needs input | `FormButton`, or `Form` on a page, with `TextField`, `SelectField`, `CheckField`, `Picker` |
| Text people wrote | `Said`. Markdown, references, any script. Never put it on the page raw. |
| A name, a time, a link to an object | `Who`, `Time`, `Reference`. For who did or wrote something, keep `tx.actor().author()` in the record and show it with `By`. It names the program that acted for a person, so that it never passes for them (ACC-11), and who answers for an agent (ACC-5). |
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

So leave content in your area at the end of your script in `web/e2e`: a view nobody can reach is a view nobody checked. A crash names the page and the read that caused it.
