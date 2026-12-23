// Other Git hosts that a repository is kept in step with.
import { ArrowDownToLine, ArrowUpFromLine } from "lucide-react";
import { useState } from "react";
import { useRead } from "../../api/client";
import type { Direction, MirrorView, RepoView } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, FormButton, Loaded, Row, Rows, SelectField, StatusMark, TextField, Time } from "../../ui";
import { canWrite } from "./Edit";

function MirrorForm(p: { repo: RepoView; now?: MirrorView }) {
  const { repo, now } = p;
  const [direction, setDirection] = useState<Direction>(now?.direction ?? "to");
  return (
    <FormButton
      op="code.set_mirror"
      editing={`repo:${repo.id}`}
      label={now ? t("Edit") : t("Add a mirror")}
      submit={t("Set mirror")}
      lasting={direction === "from" ? t("Branches from there take the place of older versions of them here. A branch that has commits only here is left as it is.") : t("Everything on these branches is sent there at once. What others changed there is left as it is.")}
      input={(form) => ({
        repo: repo.id,
        direction,
        url: String(form.get("url")).trim(),
        user: String(form.get("user")).trim() || null,
        secret: String(form.get("secret")) || null,
        branches: String(form.get("branches")).split(/[\s,]+/).filter(Boolean),
      })}
    >
      {!now && (
        <SelectField
          name="direction"
          label={t("Which side decides")}
          defaultValue={direction}
          onChange={(v) => setDirection(v as Direction)}
          options={[
            { value: "to", name: t("This repository: send changes there") },
            { value: "from", name: t("The other host: bring changes here") },
          ]}
        />
      )}
      {direction === "from" && <p className="muted">{t("Its branches can then be neither changed nor protected here, because Plumbline cannot promise what gets into them.")}</p>}
      <TextField name="url" label={t("Address")} hint={t("The one for Git, such as https://github.com/acme/app.git")} type="url" required mono defaultValue={now?.url ?? ""} />
      <TextField name="user" label={t("Name to sign in with")} hint={t("Many hosts take any name with an access token.")} defaultValue={now?.user ?? ""} />
      <TextField name="secret" label={t("Password or access token")} hint={now ? t("Leave it empty to go on with the one it has.") : t("It is kept sealed and never shown again.")} type="password" autoComplete="new-password" />
      <TextField name="branches" label={t("Only these branches")} hint={t("Names or patterns such as release/*, one on each line. All branches and tags if you leave this empty.")} rows={2} mono defaultValue={now?.branches.join("\n") ?? ""} />
    </FormButton>
  );
}

function State(p: { m: MirrorView }) {
  const { m } = p;
  if (m.state === "failing") return <StatusMark mark="warn" tone="bad">{t("Not in step")}</StatusMark>;
  if (m.state === "waiting") return <StatusMark mark="dashed">{t("Waiting for the first time")}</StatusMark>;
  return <StatusMark mark="done" tone="good">{t("In step")}</StatusMark>;
}

export function Mirrors(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.mirrors", { repo: repo.id });
  const manages = repo.access === "manage" && repo.state === "active";
  return (
    <section>
      <header>
        <h2>{t("Mirrors")}</h2>
        {manages && (read.data?.length ?? 2) < 2 && (
          <span className="actions">
            <MirrorForm repo={repo} />
          </span>
        )}
      </header>
      <Loaded read={read} empty={(all) => all.length === 0 && <p className="muted">{t("It is not kept in step with any other Git host.")}</p>}>
        {(all) => (
          <Rows label={t("Mirrors")}>
            {all.map((m) => (
              <Row
                key={m.direction}
                lead={m.direction === "from" ? <ArrowDownToLine aria-hidden="true" /> : <ArrowUpFromLine aria-hidden="true" />}
                title={m.direction === "from" ? t("From {host}", { host: m.host }) : t("To {host}", { host: m.host })}
                status={<State m={m} />}
                meta={
                  <>
                    {m.branches.length > 0 ? m.branches.join(", ") : t("All branches and tags")}
                    {m.good_at != null && <> · {rich("{count} in step {when}", { count: plural(m.known, { one: "{n} branch or tag", other: "{n} branches and tags" }), when: <Time key="when" at={m.good_at} /> })}</>}
                    {m.problem && (
                      <span className="mirror-problem" role="status">
                        <bdi>{m.problem}</bdi>
                      </span>
                    )}
                  </>
                }
                {...(canWrite(repo)
                  ? {
                      actions: (
                        <>
                          <Act op="code.mirror_now" input={{ repo: repo.id, direction: m.direction }} />
                          {manages && <MirrorForm repo={repo} now={m} />}
                          {manages && <Act op="code.stop_mirror" input={{ repo: repo.id, direction: m.direction }} label={t("Stop")} />}
                        </>
                      ),
                    }
                  : {})}
              />
            ))}
          </Rows>
        )}
      </Loaded>
    </section>
  );
}
