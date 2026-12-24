# Policy

A policy says what is allowed at most in the organization: who can see what is public, what agents may do, what can be reached from here, what merges without a person, and what is asked of evidence. It holds for everything that is there already, at once.

## For the whole organization

People who manage the organization set it under **Settings**. Only a person can, by their own sign-in:

```sh
plumbline policy get
plumbline policy set --reason "Agents propose, people decide" --allows '{"agents": {"level": "write"}, "reach": ["*.npmjs.org"], "unattended": {"allowed": true, "files": 5, "risk": "low"}, "evidence": {"first_try": true, "keep_days": 365}}'   # refused: person
```

What is left out is not limited.

- `public`: if `false`, only members see public places.
- `agents`: the most that an agent may do, whatever access it was given, and whether only managers add agents.
- `reach`: the only addresses that workflows, agents' machines and calls to outside can reach. A workflow still names the ones it uses.
- `unattended`: what may [merge without a person](pulls.md): how many files and lines, and how risky.
- `evidence`: whether a pass after a retry counts, who has to accept, and how long it is kept at least.

- `readers_open_workbenches`: whether people who can read the code and not change it may open [workbenches](workbenches.md). This is the other way round: they may only if the organization or the repository says `true`, and neither of them says `false`.

## For one place

A repository or team can ask for more than the organization does, and never for less. What holds is both together:

```sh
WEB=$(plumbline code create web --visibility private --only id)
plumbline policy set --place repo:$WEB --reason "Payments are here" --allows '{"agents": {"level": "comment"}}'   # refused: person
plumbline policy get --place repo:$WEB
```

`policy.get` says what holds in plain words, and where each limit comes from. Earlier versions stay, with who set them and why.

[Rules for branches](code.md) can be set for every repository too, also for those that come later.
