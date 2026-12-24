// Questions that anyone who is signed in can ask about a public repository (CHAT-18).
import { MessageCircleQuestion, MessagesSquare, Search } from "lucide-react";
import { useNavigate, useParams, useSearchParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Ops, QuestionLine, QuestionState, RepoView } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, CheckField, FormButton, Loaded, Notice, ObjectPage, Reference, Row, Rows, Said, Section, SelectField, StatusMark, Tabs, Tag, TextField, Time } from "../../ui";
import * as links from "./links";
import { ModerateAside, Order } from "../moderation/parts";
import { RepoPage } from "./parts";

export function QuestionMark(p: { state: QuestionState; kind: "question" | "discussion" }) {
  if (p.state === "answered") return <StatusMark mark="done" tone="good">{t("Answered")}</StatusMark>;
  if (p.state === "closed") return <StatusMark mark="crossed">{t("Closed")}</StatusMark>;
  return p.kind === "discussion" ? <StatusMark mark="half" tone="active">{t("Open")}</StatusMark> : <StatusMark mark="dashed" tone="wait">{t("Waits for an answer")}</StatusMark>;
}

function Ask(p: { repo: RepoView; about: string }) {
  const go = useNavigate();
  return (
    <FormButton
      op="questions.ask"
      label={t("Ask a question")}
      primary
      input={(f) => ({ repo: p.repo.id, title: String(f.get("title")), text: String(f.get("text")), kind: f.get("open") === "on" ? "discussion" : "question" })}
      onDone={(q) => void go(links.question(q.id))}
    >
      {p.about && <Said text={p.about} />}
      <TextField name="title" label={t("Title")} hint={t("The question in one line.")} required autoFocus maxLength={200} />
      <TextField name="text" label={t("Details")} hint={t("What you tried, what happened, and what you expected. Markdown works here. Everyone can read it.")} rows={7} required />
      <CheckField name="open" label={t("This is a discussion, without one answer")} />
    </FormButton>
  );
}

/** Whether the repository takes questions, for those who manage it. */
function Place(p: { repo: RepoView; open: boolean; about: string }) {
  return (
    <FormButton
      op="questions.set_place"
      label={p.open ? t("Change") : t("Take questions")}
      submit={p.open ? t("Save") : t("Take questions")}
      editing={undefined}
      input={(f) => ({ repo: p.repo.id, open: p.open ? f.get("open") === "on" : true, about: String(f.get("about")) })}
    >
      {!p.open && <p>{t("Anyone who is signed in can then ask here, and everyone can read it.")}</p>}
      <TextField name="about" label={t("What to know before asking")} hint={t("Shown to whoever asks. Markdown works here.")} rows={4} maxLength={5000} defaultValue={p.about} />
      {p.open && <CheckField name="open" label={t("People can ask")} defaultChecked />}
    </FormButton>
  );
}

function Line(p: { q: QuestionLine }) {
  const { q } = p;
  return (
    <Row
      lead={q.kind === "discussion" ? <MessagesSquare className="muted" aria-label={t("Discussion")} /> : <MessageCircleQuestion className="muted" aria-label={t("Question")} />}
      title={q.title}
      to={links.question(q.id)}
      meta={
        <span className="question-about">
          <span>{rich("{who}, {time}", { who: <bdi key="w">{q.asked_by.name}</bdi>, time: <Time key="t" at={q.at} /> })}</span>
          <span>{plural(q.replies, { one: "{n} reply", other: "{n} replies" })}</span>
        </span>
      }
      status={<QuestionMark state={q.state} kind={q.kind} />}
    />
  );
}

export function Questions(p: { repo: RepoView }) {
  const { repo } = p;
  const [params, setParams] = useSearchParams();
  const state = (["answered", "closed"] as const).find((s) => s === params.get("state")) ?? (params.get("state") === "all" ? undefined : "open");
  const text = params.get("q") ?? "";
  const place = useRead("questions.place", { repo: repo.id });
  const read = useAll("questions.list", { repo: repo.id, ...(state ? { state } : {}), ...(text ? { text } : {}) });
  const at = (s: string) => `${links.questions(repo.name)}${s === "open" ? "" : `?state=${s}`}`;
  return (
    <RepoPage repo={repo} at="questions">
      <Loaded read={place}>
        {(where) => (
          <>
            {!where.open && (
              <Notice title={t("No questions are taken here")}>
                <p>{where.is_public ? t("Whoever manages this repository can let everyone ask.") : t("Only a public repository can take questions from everyone.")}</p>
                {where.can_manage && where.is_public && <Place repo={repo} open={false} about={where.about} />}
              </Notice>
            )}
            <div className="questions-head">
              <Tabs label={t("Which questions")} at={at(state ?? "all")} tabs={[
                { to: at("open"), name: t("Open") },
                { to: at("answered"), name: t("Answered") },
                { to: at("closed"), name: t("Closed") },
                { to: at("all"), name: t("All") },
              ]} />
              <div className="field question-find">
                <Search aria-hidden="true" />
                <input
                  type="search"
                  aria-label={t("Find a question")}
                  placeholder={t("Find a question")}
                  defaultValue={text}
                  dir="auto"
                  onChange={(e) => {
                    const q = e.target.value;
                    setParams((now) => {
                      if (q) now.set("q", q);
                      else now.delete("q");
                      return now;
                    }, { replace: true });
                  }}
                />
              </div>
              {where.open && (
                <span className="actions">
                  {where.can_manage && <Place repo={repo} open about={where.about} />}
                  <Ask repo={repo} about={where.about} />
                </span>
              )}
            </div>
            <Loaded read={read} empty={(r) => r.items.length === 0 && where.open && <Notice title={text ? t("No question has these words in its title") : state === "open" ? t("No question waits for an answer") : t("No questions here")} />}>
              {(r) => (
                <Rows label={t("Questions")}>
                  {r.items.map((q) => (
                    <Line key={q.id} q={q} />
                  ))}
                </Rows>
              )}
            </Loaded>
          </>
        )}
      </Loaded>
    </RepoPage>
  );
}

/** A ticket for the team that will do something about it. */
function ToTicket(p: { q: Ops["questions.get"]["output"] }) {
  const teams = useAll("access.teams", {});
  const options = teams.data?.items.map((x) => ({ value: x.scope.slice("team:".length), name: x.name })) ?? [];
  if (options.length === 0) return null;
  return (
    <FormButton op="questions.make_ticket" label={t("Make a ticket")} submit={t("Make ticket")} input={(f) => ({ question: p.q.id, team: String(f.get("team")), title: String(f.get("title")) || null })}>
      <TextField name="title" label={t("Title")} defaultValue={p.q.title} maxLength={200} autoFocus />
      <SelectField name="team" label={t("Team")} options={options} />
      <p className="muted small">{t("What was asked and the answer are copied. What someone from outside wrote stays marked as untrusted.")}</p>
    </FormButton>
  );
}

export function OneQuestion() {
  const { id = "" } = useParams();
  const read = useRead("questions.get", { question: id });
  // Someone from outside has an account, and is no member here.
  const signedIn = useRead("account.me", {}).data !== undefined;
  return (
    <Loaded read={read}>
      {(q) => (
        <ObjectPage
          subject={`topic:${q.id}`}
          title={q.title}
          crumbs={[{ name: t("Code"), to: "/code" }, { name: q.repo_name, to: links.home(q.repo_name) }, { name: t("Questions"), to: links.questions(q.repo_name) }]}
          status={<QuestionMark state={q.state} kind={q.kind} />}
          facts={<span className="muted">{rich("{who}, {time}", { who: <bdi key="w">{q.asked_by.name}</bdi>, time: <Time key="t" at={q.at} /> })}</span>}
          actions={
            <>
              <ToTicket q={q} />
              {q.can_change && (
                <FormButton op="questions.rename" label={t("Rename")} submit={t("Rename")} editing={`topic:${q.id}`} input={(f) => ({ question: q.id, title: String(f.get("title")) })}>
                  <TextField name="title" label={t("Title")} defaultValue={q.title} required autoFocus maxLength={200} />
                </FormButton>
              )}
              {q.can_change && !q.closed && (
                <FormButton op="questions.close" label={t("Close")} submit={t("Close question")} input={(f) => ({ question: q.id, reason: String(f.get("reason")) })}>
                  <TextField name="reason" label={t("Why")} hint={t("Such as where it was asked before.")} required autoFocus maxLength={500} />
                </FormButton>
              )}
              {q.can_change && q.closed && <Act op="questions.reopen" input={{ question: q.id }} label={t("Open again")} />}
            </>
          }
          side={
            <>
              {q.tickets.length > 0 && (
                <Section title={t("Became")}>
                  {q.tickets.map((x) => (
                    <p key={x}>
                      <Reference subject={x} />
                    </p>
                  ))}
                </Section>
              )}
              {signedIn && <Order on={`topic:${q.id}`} by={q.by.member} mine={q.is_yours} hidden={q.hidden} />}
              {signedIn && <ModerateAside on={`topic:${q.id}`} by={q.by.member} mine={q.is_yours} hidden={q.hidden} />}
            </>
          }
        >
          {q.closed && (
            <Notice title={t("This is closed")}>
              <p dir="auto">{q.closed.reason}</p>
            </Notice>
          )}
          {q.answer_text && q.answer && (
            <Section title={t("What was asked")}>
              <Said text={q.text} />
              {q.origin.untrusted && (
                <p>
                  <Tag tone="wait">{t("Untrusted")}</Tag>
                </p>
              )}
            </Section>
          )}
          {q.answer_text && q.answer && (
            <Section title={t("Answer")}>
              <div className="question-answer">
                <Said text={q.answer_text} />
                <p className="muted small">{rich("Written by {who}, marked {time}", { who: <bdi key="w">{q.answered_by?.name}</bdi>, time: <Time key="t" at={q.answer.at} /> })}</p>
              </div>
            </Section>
          )}
        </ObjectPage>
      )}
    </Loaded>
  );
}
