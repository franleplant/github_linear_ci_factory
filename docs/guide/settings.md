# Settings

Every setting of the organization, its teams and repositories, and your own is in one list that can be searched, under **Settings**.

```sh
plumbline settings list
plumbline settings list --words "public"
plumbline settings list --place team:core
```

Each one says what holds now and where that comes from: it was set here, the organization set it for all, both ask for something, or nobody set it. It also says which operations change it, so an agent finds them the same way.

What the organization allows at most is its [policy](policy.md).
