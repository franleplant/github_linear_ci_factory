# Find and change code

You can search every repository you can read, follow names to where they are defined, and make small changes, all without a clone.

```sh
plumbline code create shop
FIRST=$(plumbline code edit shop "Begin" '[{"do": "add", "path": "src/prices.py", "text": "def tea(cups):\n    return 9 * cups\n"}]' --only commit)
plumbline code edit shop "Take orders" '[{"do": "add", "path": "src/orders.py", "text": "from prices import tea\n\ndef order(cups):\n    return tea(cups)\n"}]' --from $FIRST
```

## Search

All words have to be in the file, and files that have them side by side come first. For a name, definitions called exactly that come first. Put text with spaces in quotes, and a regular expression between slashes. Narrow it down with `repo:`, `path:` and `lang:`.

```sh
plumbline code search "tea path:src"
plumbline code search "symbol:order"
```

What was pushed a moment ago can take a little to appear, and the answer says so.

## Follow a name

```sh
plumbline code look-up shop tea --path src/orders.py
```

This goes by names and not by types, so it lists every definition with that name, the likeliest first.

## Change files

Several changes can go into one commit. Say which commit you were looking at, so that nobody's work is overwritten. With `--new-branch`, the change goes on a branch of its own, ready for a [pull request](pulls.md).

```sh
NOW=$(plumbline code commits shop --only items.0.id)
plumbline code edit shop "Say what it is for" '[{"do": "move", "path": "src/prices.py", "to": "src/menu.py"}, {"do": "write", "path": "src/orders.py", "text": "from menu import tea\n\ndef order(cups):\n    return tea(cups)\n"}]' --from $NOW --new-branch menu
```

An agent uses the same call. The commit is signed by Plumbline and names whoever made it.
