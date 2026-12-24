// Work with an agent that a client of the person sent here (FAC-38). They read all of it before it goes on.
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { MovedBy, MovedWork, MoveOut, MoveState } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, By, Loaded, Notice, Page, Reference, Said, Section, StatusMark, Time, Who, usePlaces } from "../../ui";

const names: Record<MovedBy, string> = { person: t("Person"), agent: t("Agent"), tool: t("Result of a tool") };

function State(p: { state: MoveState }) {
  switch (p.state) {
    case "waits":
      return <StatusMark mark="half" tone="wait">{t("Waits for you")}</StatusMark>;
    case "accepted":
      return <StatusMark mark="done" tone="good">{t("Goes on here")}</StatusMark>;
    case "declined":
      return <StatusMark mark="crossed">{t("Declined")}</StatusMark>;
  }
}

function Work(p: { work: MovedWork }) {
  const { next, plan = [], changes = [], conversation = [], ticket } = p.work;
  return (
    <>
      {next && (
        <Section title={t("What to do next")}>
          <Said text={next} />
        </Section>
      )}
      {(ticket || changes.length > 0) && (
        <Section title={t("What goes along")}>
          <ul>
            {ticket && (
              <li>
                <Reference subject={`ticket:${ticket}`} /> {t("The agent holds it from then on.")}
              </li>
            )}
            {changes.map((c) => (
              <li key={`${c.repo} ${c.branch}`}>
                <Reference subject={`repo:${c.repo}`} /> <bdi className="mono">{c.branch}</bdi> <span className="mono muted">{c.commit.slice(0, 10)}</span>
              </li>
            ))}
          </ul>
        </Section>
      )}
      {plan.length > 0 && (
        <Section title={t("The plan")}>
          <ol className="moved-plan">
            {plan.map((s, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: the plan never changes
              <li key={i}>
                <StatusMark mark={s.done ? "done" : "empty"}>{s.done ? t("Done") : t("To do")}</StatusMark> <bdi>{s.text}</bdi>
              </li>
            ))}
          </ol>
        </Section>
      )}
      {conversation.length > 0 && (
        <Section title={t("The conversation")}>
          <ol className="moved-words">
            {conversation.map((w, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: the conversation never changes
              <li key={i} data-by={w.by}>
                <h3>{names[w.by]}</h3>
                {w.by === "tool" ? <pre dir="auto">{w.text}</pre> : <Said text={w.text} />}
              </li>
            ))}
          </ol>
        </Section>
      )}
    </>
  );
}

function Answer(p: { of: MoveOut }) {
  const x = p.of;
  const places = usePlaces();
  const place = places.find((o) => o.value === x.place)?.name ?? x.place.slice(x.place.indexOf(":") + 1);
  return (
    <Notice title={t("Let {name} go on with this?", { name: x.agent_name })}>
      <p>{t("Everyone who can read {place} can then read all of this in the run. Look for anything that they should not see.", { place })}</p>
      <div className="actions">
        <Act op="moves.accept" input={{ move: x.id, digest: x.digest }} label={t("Go on here")} primary />
        <Act op="moves.decline" input={{ move: x.id }} label={t("Do not")} />
      </div>
    </Notice>
  );
}

export function OneMove() {
  const { id = "" } = useParams();
  const read = useRead("moves.get", { move: id });
  return (
    <Page title={t("Work sent from your machine")}>
      <Loaded read={read}>
        {(x) => (
          <>
            <p>
              <State state={x.state} /> <Who id={x.agent} /> {x.run && <Link to={`/workflows/run/${x.run}`}>{t("See the run")}</Link>}
            </p>
            <p className="muted">
              {t("Reported by")} <By of={x.by} /> <Time at={x.at} />. {t("Plumbline did not record what happened there.")}
            </p>
            {x.left.credentials > 0 && <p>{plural(x.left.credentials, { one: "{n} credential was taken out.", other: "{n} credentials were taken out." })}</p>}
            {x.left.words > 0 && <p>{plural(x.left.words, { one: "The first part of the conversation was too long and stayed there.", other: "The first {n} parts of the conversation were too long and stayed there." })}</p>}
            {x.state === "waits" && <Answer of={x} />}
            <Work work={x.work} />
          </>
        )}
      </Loaded>
    </Page>
  );
}
