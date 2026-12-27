# Tests

Plumbline reads what your tests say, so you see which one failed, what it said, and whether it can be relied on.

## Without doing anything

Run your tests in a workflow as you do anywhere else. What Node's test runner, Vitest, Jest, Mocha, Playwright, pytest, unittest, `go test`, `cargo test` and RSpec print is read when the step ends. The run shows what failed, and a pull request shows the tests that it adds or alters.

Some of them name only files unless they are asked. To see each test, run `pytest -v`, `go test -v`, `vitest --reporter=verbose` or `jest --verbose`.

## Hand over a report

With a report, any test program works, and you also see how long each test took. Most test programs can write a JUnit file. Keep it, and say what it is. This workflow lives with the code, and runs for each push:

```toml
# test.toml
name = "Test"
on = [{ event = "branch.moved" }]

[[steps]]
id = "test"
run = "make test"
keep = [{ path = "report.xml", format = "junit" }]
```

```sh
WEB=$(plumbline code create web --visibility private --only id)
git clone $SERVER/git/acme/web
cd web
mkdir -p .forge/workflows
cp ../test.toml .forge/workflows/test.toml
git add .
git commit -m "Run the tests"
git push origin HEAD:main
```

Here one test fails, and its file says why:

```xml
<testsuite name="cart">
  <testcase name="adds a line" time="0.02"/>
  <testcase name="sums prices" time="1.5"><failure message="expected 30, got 29"/></testcase>
</testsuite>
```

## See what failed

Failures come first, with what is new since the run before. `--slowest` puts the slowest first.

```sh
RUN=$(plumbline runs list --place repo:$WEB --only items.0.id)
plumbline tests results $RUN
plumbline tests results $RUN --slowest --limit 5
```

Not sure why? This gives the likely cause, with the lines and changes that support it. It is a suggestion and can be wrong.

```sh
plumbline runs explain $RUN
```

## Tests that cannot be relied on

A test that fails and passes on the same version is unreliable. Run it again, and the same test passes:

```xml
<testsuite name="cart">
  <testcase name="adds a line" time="0.02"/>
  <testcase name="sums prices" time="1.4"/>
</testsuite>
```

```sh
plumbline runs rerun $RUN
plumbline tests unreliable --place repo:$WEB
FLOW=$(plumbline tests unreliable --place repo:$WEB --only items.0.workflow)
plumbline tests history $FLOW test "cart > sums prices"
```

Say who looks after it, and which ticket is about it:

```sh
ME=$(plumbline access me --only id)
TICKET=$(plumbline tickets create core "Prices are sometimes summed wrong" --only id)
plumbline tests assign $FLOW test "cart > sums prices" --owner $ME --ticket $TICKET
```

While someone repairs it, its failures can stop counting, until a date and for a reason. Everyone sees that the check is weaker for that time.

```sh
UNTIL=$(date -d "30 days" +%s000)
plumbline tests set-aside $FLOW test "cart > sums prices" --until $UNTIL --reason "Fails when the clock changes. Being repaired."
plumbline tests take-back $FLOW test "cart > sums prices"
```
