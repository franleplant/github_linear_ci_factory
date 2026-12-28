# The interface

For everyone who builds a screen. The parts are in `web/src/ui`, and `web/src/areas/tickets` is a complete example. Areas are made from these parts, so that ten people building ten areas make one product (NAV-1).

## What it should feel like

A precise tool that someone uses all day. It is calm, it is fast, and it shows little at a time: what you came for, and what needs you. Nothing on it is decoration: whatever is drawn says something, or it goes.

**Only what matters stands out.** Ink on white, three weights of one typeface, and few lines. A page with nothing wrong on it has no color at all. No area and no kind of thing has one of its own: its icon and its name say what it is. So when something is wrong, you see it before you read it.

**One thing at a time.** A page shows what someone opened it for, what someone has to do about it, and one next step. Everything else is one click away: facts, connections, history, filters, and what is rarely done. See "What is shown, and what waits for a click".

**What repeats lines up.** In a list, the same fact is always in the same column, so one glance down answers a question. What is usual is left out, and what is said above a group is not repeated in its rows.

**The menu is dimmer than the page.** Someone looks at it for a second and at the page for an hour.

**Fast.** An action shows that it was received at once. Lists are dense, everything answers to a key, and nothing is animated that you would have to wait for.

**The mark swings when the product is not current.** The plumb bob in the corner hangs still while the page is live, and swings while the connection is gone.

## Moving around

There is one way to move around, for everything. Open a thing to go in. Press what is to its left to be back where you were, with the list as you left it.

From left to right, the screen is the way that someone came, and **each page of it is said once**:

1. **The menu marks where they began**: Inbox, Tickets, Goals. It stays marked while they are in something they opened from there, of whatever kind. It then has a small arrow, and pressing it is going back to it as it was left. What the menu does not have by itself, such as Members, is under More.
2. **The edges are what they opened since**, folded, in order. The page that the menu marks is never one of them. So one step in there is no edge, and from the third page on there is one.
3. **The page** is the only one that is live. Its path names only what is not already to its left.

A form for something new is not a place to come back to: once the ticket or the agent is made, what is to its left is the list, or what the form was opened from.

On a phone there is no room for edges. An arrow at the top leads back. It has a name beside it, except where that is what the bar at the bottom marks.

`parted` in `web/src/ui/trail.ts` is this rule, and `web/check/trail.test.ts` holds it. An area does nothing for it: `kinds` says which addresses are pages of their own. Keys: U goes back, and `[` and `]` go to the previous and the next in the list that this was opened from.

## Language

All of it is in `web/src/ui/tokens.css`, by name. The check fails on raw colors and on text sizes in pixels. All styles are loaded together, so it also fails when a selector of an area has no class in it that is only that area's. It would change other areas too.

| | |
|---|---|
| **Color** | `--text`, `--muted`, `--line` on `--bg`, the page, with `--frame` around it and `--sunk` for what lies in it, such as code. `--hover` is under the pointer and `--chosen` is where you are: the open tab, the chosen row. `--edge` borders what can be typed in, and `--rim` what can be pressed. One blue, `--chalk`, for where the keyboard is and for the line a link leads to. It is never decoration and never a button. |
| **States** | `--good`, `--warn`, `--bad`, each with a `-soft` background. They only ever mean a state, and always come with a shape and a word (`StatusMark`, `Tag`). The shape has the color, and the word has it only when something is wrong. What goes on by itself has none, because it needs nobody. |
| **Main action** | Ink, not color: `primary`. One on a page. The place that the menu marks is solid ink too, and nothing else is. |
| **Type** | Geist, and Geist Mono for what a machine named: identifiers, paths, commits, output. The title of a page is in Archivo, narrow and bold, and smaller the longer it is. Weights 400, 500 for names, and 600 for titles. Sizes: `--tiny`, `--small`, `--body`, `--large`, `--title`. If you need a sixth, the page has too many levels. |
| **Space** | `--s1` to `--s7`. Close together means belongs together. Separate with space first, then a hairline, and with a box only for something that can be picked up and moved. |
| **Density** | Rows are 40 px and controls 34 px with a mouse, 56 and 44 with a finger. Use `--row` and `--control`, and that happens by itself. |
| **Motion** | `--quick` for a change of color, `--settle` for something that arrives. Only to show where a thing came from or that it changed. Always inside `prefers-reduced-motion: no-preference`. |
| **People and agents** | People are round and agents are square, everywhere (`Avatar`, `Who`). In a list the square says it alone, and the word is read out only. On the page of one thing and in messages the word is shown too, with who answers for the agent. |
| **Icons** | `lucide-react`, 16 px, beside a word. Alone only in an `icon-button` with a label. |

**Strength is a word and five small ticks, not color.** The stronger the evidence, the more ticks are filled (`Strength` in the evidence area). Green would say "good", and a strong proof that a claim is false is not good.

**A line first, and more on asking.** What is settled is one line that opens. What someone may have to act on is open already.

## Every view has five more states

`<Loaded read={read}>` gives loading, error, offline and no access. You write the empty one, as a `Notice`: what would be here, and what to do so that something is. "Nothing here" alone is not finished. It has no picture.

`Page` and `ObjectPage` show their content once its first reads are there, or after four tenths of a second, so that no part pushes another down as someone presses it (`ui/settled.ts`). What is found later still, such as what is already written about a question, goes below what is pressed.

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

A person directs agents and judges results, so the menu shows few places and not every area: Inbox, Tickets, Pull requests, Agents, Chat, Goals, Code, and Workflows. `web/src/places.ts` says what each opens on and holds. A new area appears by itself on the page More, under "Also every day" or "Set up once". Before adding anything to a main screen, ask:

- Can only a person do it? Then it comes to them, in the Inbox.
- Can an agent do it? Then show the result, and not the tool.
- Does it answer a doubt about something on screen? Then it opens from that thing: first why it is right, then how that is known, then exactly what happened.

## What is shown, and what waits for a click

For each part of a page, ask what someone does differently because they saw it. If most people who open the page do nothing with it, it waits for a click.

| On a page | Shown | One click away |
|---|---|---|
| `ObjectPage` | title, state, `needs`, `actions`, and what it is | `more` and `side`, behind Details. `Follow`, Save, Copy link and connections are there by themselves. |
| `Page` | title, the one or two `actions` that people come for, the list | `more`, behind the button with three dots |
| `Rarely`, within `more` | nothing | what most never do with such an object, such as saving it as a template |
| `Tabs` | the two to five that people open every day | the others, with `rare: true`, behind More |
| `Section` | what the page is about | with `folded`, what answers a question that few have. Its heading stays, and `note` says how much is in it. |
| `Part` | in a form: nothing | the fields that few change. Its line says how they are now, and it opens by itself when one of them is wrong. |
| `Rows` | what it is, whose it is, and what makes someone act now | everything else, on the page that the row opens |

- **What stops work or warns is never behind a click** (NAV-12). A refusal, a hold, a weaker check, a flag, a question: give it as `needs`, or put it in the page above everything else.
- **What is closed says what it holds**, with a number where there is one: "Critical code 3".
- **Each thing is said once.** What the heading of a group says is not said again on its rows, and what has nothing in it is left out, unless people would look for it there. Several rows of one kind among others are one row that says how many.
- `actions` holds the next step for this person now, and usually only one. If there is none, it is empty.
- What is behind Details or the three dots keeps its key and its place in the command menu. Those who use something often do not need the button.
- Details stay as someone left them, on every page. "Show everything right away" under Appearance opens all of it, for those who want that.

### What waits behind a mark

A page has few words, and each helps someone decide or act.

- What explains a field or a section is a `Tip`: a small mark beside its name that opens under the pointer, with the keyboard, and by a tap. Give a field `hint`, and a `Section` `about`.
- What someone has to know before they act is written out. Give a field `tell`: who will read it, what cannot be undone, what is shown only once. What stops work or warns is never in a tip.
- What a list leaves out of a row is a `Peek`, shown to whoever stays on the row. With a finger the row opens instead, so a `Peek` holds only what the page of the row says too.
- Say a state once. If a heading or a mark says it, no sentence below repeats it, and a value that every row shares is in none of them.
- In a list, what stands still comes first, and numbers stand below each other.

## Building a page

| For | Use |
|---|---|
| A list, settings, a board | `Page` with `title`, `actions`, `tabs` |
| One object | `ObjectPage`. State under the title, and conversation last. The next step is in the bar at the bottom, which is always on screen, with the previous and the next of the list. Where there is neither, Details stands beside the title and there is no bar. Facts, connections and all other actions are behind Details, which every area has in the same place, on the full stop key. |
| Reading | `useRead(op, input)` in a `Loaded`. It stays current by itself. |
| Lists | They come in pages of about 100. `useAll(op, input)` reads all of it, for choosing or finding a name. For a list that grows with every day of work, `useRead` and a `More`. A check finds screens that stop after the first page. |
| One action | `Act`. It has the operation's name and key, is in the command menu, shows refusals, and can be copied as an MCP request. |
| An action that needs input | `FormButton`, or `Form` on a page, with `TextField`, `SelectField`, `CheckField`, `Picker` |
| Text people wrote | `Said`. Markdown, references, any script. Never put it on the page raw. |
| A sentence from the server | `fromServer`, or `plainly` where it may name an operation as agents do. `plainly` gives the words that are on the button. |
| A name, a time, a link to an object | `Who`, `Time`, `Reference`, and `Commit` for a commit by its short id. For who did or wrote something, keep `tx.actor().author()` in the record and show it with `By`. It names the program that acted for a person, so that it never passes for them (ACC-11), and who answers for an agent (ACC-5). |
| Who can reach a place: a repository, team, project, channel | `PlaceAccess`, with `LevelSelect` where only a level is chosen |
| Something to copy: a command, an address, a secret shown once | `Copyable`. Make the secret with `useSecret`, and send only its hash. |
| A part of an object: comment, evidence item, log line | `Anchored`, which gives it an address |
| Lists | `Rows` and `Row`, and `TicketRows` for tickets, in columns that line up. What is said beside each name goes in `cells`, with `cells={n}` on `Rows`, so that each fact is in a column. For times in a column, `<Time style="age">`, last. J, K, arrows and Enter work. `More` for the next page. Where many things are answered one after the other, the open one stands beside the list, a letter answers it (`keys` of `Act`, `letter` of `FormButton`), and the next one opens: see Triage. Where each takes a page of its own, that page says what someone answered and leads to the next (N): see `Yours.tsx` of pull requests. |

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

`node web/check/fields.ts` finds requests that hold a field their operation does not take. TypeScript lets those through when they come from a variable or with `...`, and the server refuses them.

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
