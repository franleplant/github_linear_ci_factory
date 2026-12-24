// An agent of one's own (FAC-31): where one talks with it, whom it asked for what in which words, what waits
// for a yes, and what it looks out for.
import { MessageCircle } from "lucide-react";
import { Link, useNavigate } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { HandedOut, HandedState, Standing, StandingEvery } from "../../api/ops.gen";
import { number, t } from "../../text";
import { Act, CheckField, FormButton, Loaded, Notice, Reference, Said, Section, SelectField, StatusMark, TextField, Time, Who, useMembers, usePlaces } from "../../ui";
import { AreaPage } from "./Agents";

/** Writes to one's own agent from elsewhere, such as the box, and goes to that conversation. */
export function useSaying() {
  const mine = useRead("assistant.show", {}).data?.yours;
  const name = useMembers().get(mine?.agent ?? "")?.name;
  const act = useAct("chat.post");
  const go = useNavigate();
  const say = (text: string, then: () => void) => {
    if (!mine || act.isPending) return;
    const onSuccess = () => {
      then();
      void go(`/chat/c/${mine.conversation.slice("channel:".length)}`);
    };
    act.mutate({ conversation: mine.conversation, text }, { onSuccess });
  };
  return { to: mine ? (name ?? "") : "", say, error: act.error };
}

const every: { value: StandingEvery; name: string }[] = [
  { value: "hour", name: t("Every hour") },
  { value: "day", name: t("Every day") },
  { value: "week", name: t("Every week") },
];

function State(p: { state: HandedState }) {
  switch (p.state) {
    case "waits":
      return <StatusMark mark="half" tone="wait">{t("Waits for you")}</StatusMark>;
    case "working":
      return <StatusMark mark="half" tone="active">{t("Under way")}</StatusMark>;
    case "done":
      return <StatusMark mark="done" tone="good">{t("Done")}</StatusMark>;
    case "failed":
      return <StatusMark mark="failed" tone="bad">{t("Not done")}</StatusMark>;
    case "declined":
      return <StatusMark mark="crossed">{t("Not sent")}</StatusMark>;
  }
}

function To(p: { of: HandedOut }) {
  const [kind = "", id = ""] = p.of.to.split(":");
  return kind === "workflow" ? <Link to={`/workflows/w/${id}`}><bdi>{p.of.to_name}</bdi></Link> : <Who id={id} />;
}

/** Something it wants to send, word for word. */
function Waiting(p: { of: HandedOut }) {
  const x = p.of;
  const where = useWhere();
  const answer = { handed: x.id, text: x.text };
  return (
    <Notice title={t("Send this to {name}?", { name: x.to_name })}>
      <blockquote>
        <Said text={x.text} />
      </blockquote>
      <p className="muted">
        {x.known_place ? t("These are not your words, so you are asked. Everyone in {place} can read them there.", { place: where(x.place) }) : t("Nothing of yours went to {place} before. Everyone there can read it. After this, your own messages can go there without asking.", { place: where(x.place) })}
      </p>
      <div className="actions">
        <Act op="assistant.answer" input={{ ...answer, agree: true }} label={t("Send exactly this")} primary />
        <Act op="assistant.answer" input={{ ...answer, agree: false }} label={t("Do not send it")} />
      </div>
    </Notice>
  );
}
function useWhere() {
  const places = usePlaces();
  return (place: string) => places.find((x) => x.value === place)?.name ?? place.slice(place.indexOf(":") + 1);
}

function StandingForm(p: { of?: Standing }) {
  const x = p.of;
  return (
    <FormButton
      op="assistant.set_standing"
      label={x ? t("Change") : t("Add")}
      submit={t("Save")}
      editing={x && `standing:${x.id}`}
      input={(form) => ({ ...(x && { standing: x.id }), text: String(form.get("text")), every: String(form.get("every")) as StandingEvery })}
    >
      <TextField name="text" label={t("What should it look out for?")} hint={t("Such as: tell me when a customer reports a payment problem.")} rows={3} maxLength={2000} required autoFocus {...(x && { defaultValue: x.text })} />
      <SelectField name="every" label={t("How often?")} options={every} defaultValue={x?.every ?? "day"} />
    </FormButton>
  );
}

function StandingRow(p: { of: Standing }) {
  const x = p.of;
  return (
    <li>
      <Said text={x.text} />
      <p className="small muted">
        {every.find((e) => e.value === x.every)?.name} · {x.looked ? <>{t("Last looked")} <Time at={x.looked} /></> : t("Has not looked yet")} · {x.told ? <>{t("Last wrote to you")} <Time at={x.told} /></> : t("Nothing to say so far")}
      </p>
      <div className="actions">
        <StandingForm of={x} />
        <Act op="assistant.end_standing" input={{ standing: x.id }} label={t("End")} />
      </div>
    </li>
  );
}

/** What holds for everyone's (ADM-1). */
function ForEveryone() {
  const p = useRead("assistant.policy", {}).data;
  const role = useRead("access.me", {}).data?.role;
  if (!p) return null;
  return (
    <Section title={t("For everyone here")}>
      <p>
        {p.allowed ? t("Each person may have an agent of their own, and a new one may spend up to {n} dollars in 30 days.", { n: number(p.dollars_a_month) }) : t("Nobody may have an agent of their own. Those there are wait.")}{" "}
        {(role === "owner" || role === "admin") && <FormButton
          op="assistant.set_policy"
          label={t("Change")}
          submit={t("Save")}
          editing="rule:assistants:org"
          input={(form) => ({ allowed: form.get("allowed") !== null, dollars_a_month: Number(form.get("dollars")), reason: String(form.get("reason")) })}
        >
          <CheckField name="allowed" label={t("People may have an agent of their own")} defaultChecked={p.allowed} />
          <TextField name="dollars" type="number" min={0} max={100000} label={t("The most a new one may spend in 30 days, in dollars")} required defaultValue={String(p.dollars_a_month)} />
          <TextField name="reason" label={t("Why")} rows={2} required />
        </FormButton>}
      </p>
    </Section>
  );
}

export function Mine() {
  const read = useRead("assistant.show", {});
  return (
    <AreaPage at="/agents/mine">
      <Loaded read={read}>
        {(x) => {
          if (!x.yours)
            return (
              <Notice title={x.allowed ? t("You have no agent of your own yet") : t("This organization does not let people have one")}>
                <p>{t("It works for you across Plumbline. You talk with it in a conversation that nobody else reads. It finds things, hands work to other agents, and tells you what came of it.")}</p>
                {x.allowed ? (
                  <FormButton op="assistant.begin" primary label={t("Get one")} submit={t("Begin")} input={(form) => ({ name: String(form.get("name")), dollars_a_month: Number(form.get("dollars")) })}>
                    <TextField name="name" label={t("What do you want to call it?")} required autoFocus maxLength={60} />
                    <TextField name="dollars" type="number" min={1} max={x.dollars_a_month} label={t("The most it may spend in 30 days, in dollars")} required defaultValue={String(x.dollars_a_month)} />
                    <p className="muted">{t("It reads what everyone here can read, and changes nothing itself. Before words go to a place for the first time, it shows them to you.")}</p>
                  </FormButton>
                ) : (
                  <Link to={`/agents/rule/${encodeURIComponent("assistants:org")}`}>{t("See the rule")}</Link>
                )}
              </Notice>
            );
          const waits = x.handed.filter((h) => h.state === "waits");
          const rest = x.handed.filter((h) => h.state !== "waits");
          return (
            <>
              <p className="mine-who">
                <Who id={x.yours.agent} />
                <Link className="button" data-primary to={`/chat/c/${x.yours.conversation.slice("channel:".length)}`}>
                  <MessageCircle aria-hidden="true" />
                  {t("Talk with it")}
                </Link>
                <Link to={`/agents/a/${x.yours.agent}`}>{t("What it may do and spend")}</Link>
              </p>
              {waits.map((h) => (
                <Waiting key={h.id} of={h} />
              ))}
              <Section title={t("What it asked of others")}>
                {rest.length === 0 ? (
                  <p className="muted">{t("Nothing yet. Every text that leaves your conversation is listed here, word for word.")}</p>
                ) : (
                  <ol className="record">
                    {rest.map((h) => (
                      <li key={h.id}>
                        <Time at={h.at} />
                        <div>
                          <To of={h} /> <State state={h.state} /> {h.run && <Reference subject={`run:${h.run}`} />}
                          <Said text={h.text} />
                          {h.note && <p className="small muted" dir="auto">{h.note}</p>}
                        </div>
                      </li>
                    ))}
                  </ol>
                )}
                {x.handed.length >= 100 && <p className="small muted">{t("The latest {n} are shown.", { n: number(x.handed.length) })}</p>}
              </Section>
              <Section title={t("What it looks out for")} actions={<StandingForm />}>
                {x.standing.length === 0 ? (
                  <p className="muted">{t("Nothing. Tell it what you want to hear about, and it writes to you when it finds something.")}</p>
                ) : (
                  <ul className="record">
                    {x.standing.map((s) => (
                      <StandingRow key={s.id} of={s} />
                    ))}
                  </ul>
                )}
              </Section>
              <p>
                <Act op="assistant.end" input={{}} label={t("Let it go")} />
              </p>
            </>
          );
        }}
      </Loaded>
      <ForEveryone />
    </AreaPage>
  );
}
