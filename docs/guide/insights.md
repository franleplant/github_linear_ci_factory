# Insights

Insights show how a team's work goes, and each number comes with the tickets it counts, so you can check it.

## A team

```sh
plumbline insights team core
plumbline insights team core --weeks 4
```

You see how many tickets were created and finished in each week and by whom, people or agents, how long tickets stay in each state, how old the open ones are, and how many were reopened. `usual` is the middle one, and `slow` is what one in ten takes longer than.

## A plan

For a [project](projects.md) or a [cycle](cycles.md), you also see what came into the plan after it began and what left it.

```sh
PROJECT=$(plumbline projects create "New shop" --teams core --only id)
plumbline insights team core --project $PROJECT
```

Use the numbers to find what holds work up. They do not say how well someone works, and there are none for single people.
