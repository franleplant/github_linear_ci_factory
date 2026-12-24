// Workflows to start from. Each is short, works as it is, and shows one way to use them.
import { t } from "../../text";

export type Starter = { name: string; about: string; text: string };
/** The first is what a new workflow begins as. */
export const starters: Starter[] = [
  {
    name: t("Empty"),
    about: t("Nothing yet. Add what starts it, and then its steps."),
    text: `name = ""
on = []
steps = []
`,
  },
  {
    name: t("Say hello"),
    about: t("Starts by hand and says hello."),
    text: `name = "Hello"
about = "Says hello"
on = [{ by_hand = true }]

[[steps]]
id = "hello"
run = "echo Hello"
`,
  },
  {
    name: t("Test every push"),
    about: t("Runs commands on each new version of a repository, and reports a check."),
    text: `name = "Test every push"
about = "Runs the tests on each new version of any branch"
on = [{ event = "branch.moved" }, { by_hand = true }]

[[steps]]
id = "test"
name = "Tests"
image = "docker.io/library/node:24"
run = """
npm ci
npm test
"""
# Reported for this exact version. Branch rules can require it by this name.
check = "tests"
minutes = 15
`,
  },
  {
    name: t("Follow up on closed tickets"),
    about: t("Does something in Plumbline when something else happens there."),
    text: `name = "Check on finished work"
about = "A week after a ticket is closed, asks whether it held up"
on = [{ event = "ticket.closed" }]

# What it can change has to be said here. Whoever turns it on sees this.
[may]
write = ["team:core"]

[[steps]]
id = "later"
name = "Wait a week"
wait = { minutes = 10080 }

[[steps]]
id = "ask"
name = "Ask whether it held up"
act = { op = "tickets.create", input = { team = "core", title = "Did {{ event.subject }} hold up?" } }
`,
  },
  {
    name: t("Every weekday morning"),
    about: t("Runs on a schedule, in a time zone."),
    text: `name = "Morning check"
about = "Looks at the site every weekday at nine"

[[on]]
schedule = "0 9 * * 1-5"
zone = "Etc/UTC"

[may]
reach = ["example.com"]

[[steps]]
id = "look"
name = "Look at the site"
call = { url = "https://example.com/", ignore_answer = true }
retries = 2
`,
  },
  {
    name: t("Deploy with approval"),
    about: t("Goes out in parts, and back by itself if it is not healthy."),
    text: `name = "Deploy"
about = "Deploys the default branch to production, a tenth first"
on = [{ by_hand = true }]

[may]
deploy = ["production"]

[[steps]]
id = "build"
name = "Build"
run = "make build"
keep = [{ path = "dist/**" }]

[[steps]]
id = "out"
name = "Deploy in parts"
take = ["build"]
# $TARGET and $PERCENT say where to and how much. $ROLLBACK is set on the way back.
run = "./deploy.sh"
deploy = { to = "production", parts = [10, 100], minutes = 10, healthy = "curl -fsS https://example.com/health" }
`,
  },
];

/** The same, for a team that there is. */
export const startersFor = (team: string): Starter[] =>
  starters.map((s) => ({ ...s, text: s.text.replaceAll('"team:core"', `"team:${team}"`).replaceAll('team = "core"', `team = "${team}"`) }));
