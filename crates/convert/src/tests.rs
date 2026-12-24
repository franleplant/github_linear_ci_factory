use super::*;
use proptest::prelude::*;
use workflows::definition::{Known, problems};

/// Converted, read back, and without anything the checker of workflows objects to.
fn all(path: &str, text: &str) -> Vec<(Definition, Vec<Note>)> {
    let made = convert(path, text).unwrap();
    let read = |c: Converted| {
        let d = definition::read(&c.text).unwrap_or_else(|p| panic!("{p:?}\n{}", c.text));
        let wrong = problems(&d, &Known { event: &|_| true, op: &|_| true });
        assert!(wrong.is_empty(), "{wrong:?}\n{}", c.text);
        for run in d.steps.iter().filter_map(|s| s.run.as_ref()) {
            assert!(bash(&["-n"], run, &[]).0, "{run}");
        }
        (d, c.notes)
    };
    made.into_iter().map(read).collect()
}
fn github(text: &str) -> (Definition, Vec<Note>) {
    all(".github/workflows/test.yml", text).remove(0)
}
fn circle(text: &str) -> Vec<(Definition, Vec<Note>)> {
    all(".circleci/config.yml", text)
}
/// Whether it went well, and what it said.
fn bash(args: &[&str], run: &str, env: &[(&str, &str)]) -> (bool, String) {
    let mut c = std::process::Command::new("bash");
    let out = c.args(args).arg("-c").arg(run).envs(env.iter().copied()).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
}
fn parts(notes: &[Note]) -> Vec<&str> {
    notes.iter().map(|n| n.part.as_str()).collect()
}

#[test]
fn an_ordinary_pipeline_of_github_comes_out_whole() {
    let (d, notes) = github(
        r#"
name: Test
on:
  push:
    branches: [main, 'release/**']
  pull_request:
  workflow_dispatch:
    inputs:
      deep: { type: boolean, default: false }
concurrency: { group: "t-${{ github.ref }}", cancel-in-progress: true }
env: { CI_LEVEL: 2 }
jobs:
  test:
    name: Unit tests
    runs-on: ubuntu-latest
    timeout-minutes: 10
    strategy:
      matrix:
        node: [20, 22]
        exclude: [{ node: 20 }]
    services:
      db: { image: "postgres:16", env: { POSTGRES_PASSWORD: x }, ports: ["5432:5432"] }
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with: { node-version: "${{ matrix.node }}", cache: npm }
      - run: npm ci
      - name: Test
        run: npm test -- --deep=${{ inputs.deep }}
        env: { TOKEN: "${{ secrets.API }}" }
      - uses: actions/upload-artifact@v4
        if: always()
        with: { name: out, path: dist }
  publish:
    needs: test
    if: github.ref == 'refs/heads/main' && github.event_name == 'push'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/download-artifact@v4
        with: { name: out, path: site }
      - run: ls site
"#,
    );
    assert_eq!(d.on[0].when.as_deref(), Some("(event.data.branch == 'main' || event.data.branch matches 'release/*')"));
    assert_eq!(d.on[1].event.as_deref(), Some("pull.tried"));
    assert!(d.on[2].by_hand && d.inputs[0].name == "deep");
    let (test, publish) = (&d.steps[0], &d.steps[1]);
    assert_eq!((test.check.as_deref(), test.minutes), (Some("Unit tests"), Some(10)));
    assert_eq!(test.image.as_deref(), Some("node:{{ each.node }}"));
    assert_eq!((test.combinations().len(), test.services[0].port), (1, 5432));
    assert_eq!((test.env["CI_LEVEL"].as_str(), test.secrets.as_slice()), ("2", &["API".to_owned()][..]));
    assert!(test.run.as_ref().unwrap().contains("--deep=${INPUTS_DEEP}"), "{:?}", test.run);
    assert_eq!((test.keep[0].path.as_str(), test.cache[0].name.as_str()), ("dist/**", "npm"));
    assert_eq!(publish.needs, Some(vec!["test".into()]));
    assert_eq!(publish.take, ["test"]);
    let when = "event.data.branch == 'main' && event.kind in ['branch.moved', 'tag.moved']";
    assert_eq!(
        publish.when.as_deref(),
        Some(format!("({}) && ({})", when.split(" && ").next().unwrap(), when.split(" && ").nth(1).unwrap()).as_str())
    );
    // Only what it may reach is left to look at.
    assert_eq!(notes.len(), 1, "{notes:?}");
}

#[test]
fn what_cannot_be_converted_is_named_and_does_not_pass() {
    let (d, notes) = github(
        r#"
on: [push, issues]
permissions: { contents: write, id-token: write }
jobs:
  mac: { runs-on: macos-14, steps: [{ run: make }] }
  a:
    needs: mac
    runs-on: ubuntu-latest
    steps:
      - uses: someone/magic@v3
      - run: echo ${{ toJSON(github) }}
  b:
    if: ${{ fromJSON(needs.a.outputs.x).y }}
    runs-on: ubuntu-latest
    steps: [{ run: "true" }]
  c:
    runs-on: ubuntu-latest
    steps:
      - if: hashFiles('x') != ''
        run: echo never
      - run: echo done
  d: { uses: ./.github/workflows/other.yml }
"#,
    );
    let said = parts(&notes);
    for p in [
        "issues",
        "write: contents",
        "id-token: write",
        "mac: runs-on: macos-14",
        "needs: mac",
        "a: uses: someone/magic",
        "${{ toJSON(github) }}",
        "if: hashFiles('x') != ''",
        "uses: ./.github/workflows/other.yml",
    ] {
        assert!(said.contains(&p), "{p} in {said:?}");
    }
    assert!(notes.iter().all(|n| !n.why.is_empty() && !n.instead.is_empty()));
    let step = |id: &str| d.steps.iter().find(|s| s.id == id).unwrap();
    assert!(!bash(&["-e"], step("a").run.as_ref().unwrap(), &[]).0);
    assert!(!bash(&["-e"], step("d").run.as_ref().unwrap(), &[]).0);
    assert_eq!(step("b").when.as_deref(), Some("false"));
    assert_eq!(bash(&["-e"], step("c").run.as_ref().unwrap(), &[]), (true, "done\n".into()));
}

/// The parts of a job keep apart, hand on what they say they hand on, and stop where they stop there.
#[test]
fn the_steps_of_a_job_behave_as_they_did() {
    let (d, _) = github(
        r#"
on: workflow_dispatch
jobs:
  a:
    runs-on: ubuntu-latest
    outputs: { v: "${{ steps.one.outputs.v }}" }
    steps:
      - id: one
        run: |
          echo "v=1 and 2" >> "$GITHUB_OUTPUT"
          echo "WHO=ada" >> $GITHUB_ENV
          cd /
      - run: '[ "$PWD" != / ] && echo "$WHO ${{ steps.one.outputs.v }}"'
      - run: exit 0
      - run: "false"
        continue-on-error: true
      - run: |
          echo before
          false
          echo not this
      - run: echo skipped
      - if: failure()
        run: echo failed
      - if: always() && steps.one.outputs.v == '1 and 2'
        run: echo always
"#,
    );
    let run = d.steps[0].run.as_ref().unwrap();
    let out = std::env::temp_dir().join(format!("convert-{}", std::process::id()));
    let (well, said) = bash(&["-e"], run, &[("OUTPUT", out.to_str().unwrap())]);
    assert_eq!((well, said.as_str()), (false, "ada 1 and 2\nbefore\nfailed\nalways\n"), "{run}");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "v=1 and 2\n");
    std::fs::remove_file(out).unwrap();
}

/// Text from outside, such as a branch, is never read as a command.
#[test]
fn values_reach_a_command_only_as_values() {
    let (d, _) = github(
        "on: push\njobs: { a: { runs-on: ubuntu-latest, steps: [{ run: 'echo \"${{ github.ref_name }}\"' }] } }",
    );
    let s = &d.steps[0];
    let (name, value) = s.env.iter().next().unwrap();
    assert_eq!(value, "{{ event.data.branch }}");
    let evil = "$(echo bad)`echo bad`\"; echo bad";
    assert_eq!(bash(&["-e"], s.run.as_ref().unwrap(), &[(name, evil)]).1, format!("{evil}\n"));
}

#[test]
fn braces_for_another_program_stay_as_they_were() {
    let all = [
        "echo '{{.Id}}' {{x}} \"{{y}}\"",
        "a=\"$(echo '{{.Id}}' \"{{{b\")\"; echo \"$a {{ \\\" {{\"",
        "# isn't {{ this\necho '{{'",
    ];
    for run in all {
        let made = script::braces(run).unwrap();
        assert!(!made.contains("{{"), "{made}");
        assert_eq!(bash(&["-e"], run, &[]), bash(&["-e"], &made, &[]), "{made}");
    }
    assert_eq!(script::braces("cat <<X\n{{ a }}\nX"), None);
}

#[test]
fn a_matrix_that_adds_settings_is_written_out() {
    let (d, _) = github(
        "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    strategy: { matrix: { v: [1, 2], include: [{ v: 2, extra: yes }, { v: 3 }] } }\n    steps: [{ run: 'echo ${{ matrix.v }}' }]",
    );
    let each = d.steps[0].each.as_ref().unwrap();
    assert_eq!(each, &serde_json::json!([{ "v": 1 }, { "v": 2, "extra": "yes" }, { "v": 3 }]));
}

#[test]
fn each_workflow_of_circleci_becomes_one_here() {
    let made = circle(
        r#"
version: 2.1
orbs: { node: circleci/node@5 }
parameters: { deep: { type: boolean, default: false } }
executors:
  js: { parameters: { v: { type: string, default: "20" } }, docker: [{ image: "node:<< parameters.v >>" }, { image: "postgres:16" }], resource_class: large }
commands:
  hello:
    parameters: { to: { type: string, default: world }, loud: { type: boolean, default: false } }
    steps:
      - run: echo "Hello << parameters.to >>"
      - when: { condition: << parameters.loud >>, steps: [{ run: echo "!" }] }
jobs:
  test:
    parameters: { v: { type: string } }
    executor: { name: js, v: << parameters.v >> }
    steps:
      - checkout
      - hello: { to: "$HOME team", loud: true }
      - run: { name: Deep, command: "echo << pipeline.parameters.deep >> $CIRCLE_BRANCH" }
      - save_cache: { key: 'n-{{ checksum "package-lock.json" }}', paths: [node_modules] }
      - persist_to_workspace: { root: ., paths: [dist] }
      - store_test_results: { path: reports }
  ship:
    docker: [{ image: "cimg/base:stable" }]
    steps:
      - attach_workspace: { at: . }
      - node/install
      - run: ./ship --key "$DEPLOY_TOKEN"
workflows:
  main:
    jobs:
      - test: { matrix: { parameters: { v: ["20", "22"] } } }
      - hold: { type: approval, requires: [test], filters: { branches: { only: [main, "/release\\/.*/"] } } }
      - ship: { requires: [hold], filters: { branches: { only: main } } }
  nightly:
    triggers: [{ schedule: { cron: "0 3 * * *", filters: { branches: { only: main } } } }]
    jobs: [{ test: { v: "20" } }]
"#,
    );
    assert_eq!(made.len(), 2);
    let (d, notes) = &made[0];
    let [test, hold, ship] = &d.steps[..] else { panic!("{:?}", d.steps) };
    assert_eq!(
        (test.image.as_deref(), test.services.len(), test.combinations().len()),
        (Some("node:{{ each.v }}"), 1, 2)
    );
    let run = test.run.as_ref().unwrap();
    let said = bash(&["-e"], run, &[("INPUT_DEEP", "false"), ("CIRCLE_BRANCH", "main"), ("HOME", "/h")]);
    assert_eq!(said, (true, "Hello /h team\n!\nfalse main\n".into()), "{run}");
    assert_eq!(test.env["INPUT_DEEP"], "{{ inputs.deep }}");
    assert_eq!(
        (test.cache[0].key.as_slice(), test.keep[1].format.as_deref()),
        (&["package-lock.json".to_owned()][..], Some("junit"))
    );
    assert_eq!(hold.when.as_deref(), Some("(event.data.branch == 'main' || event.data.branch matches 'release/*')"));
    assert_eq!(ship.take, ["test"]);
    assert_eq!(ship.when.as_deref(), Some("((event.data.branch == 'main')) && steps.hold.output.answer == 'Go on'"));
    assert_eq!(ship.secrets, ["DEPLOY_TOKEN"]);
    assert!(parts(notes).contains(&"node/install (circleci/node@5)"), "{notes:?}");
    assert_eq!(made[1].0.on[0].schedule.as_deref(), Some("0 3 * * *"));
    assert_eq!(made[1].0.steps[0].image.as_deref(), Some("node:20"));
}

#[test]
fn what_is_no_pipeline_is_refused() {
    for text in ["", "a: b", "[1, 2]", "jobs: {", "a: &a [*a]"] {
        assert!(convert(".github/workflows/x.yml", text).is_err(), "{text}");
    }
}

/// Bits of pipelines in any order.
fn bits() -> impl Strategy<Value = String> {
    let word = prop::sample::select(vec![
        "on",
        "push",
        "jobs",
        "a",
        "steps",
        "run",
        "uses",
        "if",
        "${{ matrix.x }}",
        "${{ secrets.K }}",
        "matrix",
        "strategy",
        "actions/checkout@v4",
        "always()",
        "include",
        "needs",
        "'x'",
        "\"$(y)\"",
        "env",
        "with",
        "workflows",
        "version",
        "2.1",
        "commands",
        "when",
        "<< parameters.p >>",
        "{{ x }}",
        "docker",
        "image",
        "\\",
        "'",
        "é",
        "&x",
        "*x",
    ]);
    let line = (0usize..5, prop::bool::ANY, word.clone(), word)
        .prop_map(|(deep, list, k, v)| format!("{}{}{k}: {v}\n", "  ".repeat(deep), if list { "- " } else { "" }));
    prop::collection::vec(line, 0..12).prop_map(|l| l.concat())
}
proptest! {
    #[test]
    fn nothing_makes_it_fall_over(text in bits(), y in any::<String>()) {
        for path in [".github/workflows/x.yml", ".circleci/config.yml"] {
            for t in [&text, &y, &format!("on: push\njobs:\n  a:\n    steps:\n      - {text}"), &format!("version: 2.1\njobs:\n  build:\n    steps:\n      - {text}")] {
                if let Ok(made) = convert(path, t) {
                    for c in made {
                        prop_assert!(definition::read(&c.text).is_ok(), "{}", c.text);
                    }
                }
            }
        }
    }
    /// A command stays the same, whatever is in it.
    #[test]
    fn a_command_without_expressions_is_kept_as_it_is(run in "[ -~]{0,60}") {
        prop_assume!(!run.contains("{{") && !run.trim().is_empty());
        let y = serde_json::json!({ "on": "push", "jobs": { "a": { "runs-on": "ubuntu-latest", "steps": [{ "run": run }] } } });
        let made = convert(".github/workflows/x.yml", &y.to_string()).unwrap();
        let d = definition::read(&made[0].text).unwrap();
        prop_assert!(d.steps[0].run.as_ref().unwrap().contains(run.trim_end()));
    }
}
