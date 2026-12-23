// The pages for people who are not in the organization: a team's public form, and how what they
// sent stands (PLAN-15). Nobody signs in here.
import { useState } from "react";
import { Route, Routes, useLocation, useNavigate, useParams } from "react-router";
import { hashOf, useRead } from "../../api/client";
import type { Progress } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Form, Loaded, type Mark, Notice, Said, Section, StatusMark, TextField, Time, type Tone, Who } from "../../ui";
import type { Detail, Ticket } from "./types";
import "./tickets.css";

const stands: Record<Progress, { mark: Mark; name: string; tone?: Tone }> = {
  received: { mark: "dashed", name: t("Received. The team has not decided on it yet.") },
  planned: { mark: "empty", name: t("Planned. It will be done, and nobody has begun yet.") },
  started: { mark: "half", name: t("Started. Someone is working on it."), tone: "active" },
  done: { mark: "done", name: t("Done"), tone: "good" },
  closed: { mark: "crossed", name: t("Closed. It will not be done, or someone else had asked for it before.") },
};

/** Long enough that nobody can guess it. It stays in the address behind #, which no server sees. */
const newCode = (): string => Array.from(crypto.getRandomValues(new Uint8Array(20)), (b) => b.toString(16).padStart(2, "0")).join("");

function Send() {
  const { team = "" } = useParams();
  const go = useNavigate();
  const read = useRead("intake.form", { team });
  const [code] = useState(newCode);
  const [hash, setHash] = useState("");
  if (!hash) void hashOf(code).then(setHash);
  return (
    <Loaded read={read}>
      {(form) => (
        <>
          <h1>{rich("Write to {team}", { team: <bdi key="team">{form.name}</bdi> })}</h1>
          <Said text={form.introduction} />
          <Form
            op="intake.submit"
            submit={t("Send")}
            input={(x) => ({ team, title: String(x.get("title")), text: String(x.get("text")), email: String(x.get("email")).trim() || null, code_hash: hash })}
            onDone={() => void go(`/send/${team}/sent#${code}`)}
          >
            <TextField name="title" label={t("What is it about")} required maxLength={200} />
            <TextField name="text" label={t("Tell us more")} rows={6} />
            <TextField name="email" label={t("Email address")} hint={t("Only the team sees it. It is used to tell you when something happens.")} type="email" autoComplete="email" />
          </Form>
        </>
      )}
    </Loaded>
  );
}

function Sent() {
  const code = useLocation().hash.slice(1);
  const read = useRead("intake.status", { code }, code !== "");
  if (!code)
    return (
      <Notice title={t("This address is not complete")}>
        <p>{t("Open the whole link that you kept when you sent your message. Its last part, after #, is what shows that it is yours.")}</p>
      </Notice>
    );
  return (
    <Loaded read={read}>
      {(x) => {
        const { mark, name, tone } = stands[x.progress];
        return (
          <>
            <h1 dir="auto">{x.title}</h1>
            <p className="muted">{rich("Sent to {team} {when}", { team: <bdi key="team">{x.team}</bdi>, when: <Time key="when" at={x.sent_at} /> })}</p>
            <p>
              <StatusMark mark={mark} {...(tone ? { tone } : {})}>
                {name}
              </StatusMark>
            </p>
            <Notice title={t("Keep the address of this page")}>
              <p>{t("It is the only way back here. Anyone who has it can read this and answer for you.")}</p>
            </Notice>
            {x.said.length > 0 && (
              <ol className="updates exchange" aria-label={t("Messages")}>
                {x.said.map((m, i) => (
                  <li key={i}>
                    <header>
                      <strong>{m.from_team ? <bdi>{x.team}</bdi> : t("You")}</strong> <Time at={m.at} />
                    </header>
                    <Said text={m.text} />
                  </li>
                ))}
              </ol>
            )}
            <Form key={x.said.length} op="intake.add" submit={t("Send")} input={(f) => ({ code, text: String(f.get("text")) })}>
              <TextField name="text" label={t("Add something")} required rows={3} />
            </Form>
          </>
        );
      }}
    </Loaded>
  );
}

export function FromOutside() {
  return (
    <main className="outside">
      <Routes>
        <Route path="send/:team" element={<Send />} />
        <Route path="send/:team/sent" element={<Sent />} />
      </Routes>
    </main>
  );
}

/** On the ticket's page: who sent it, and what was said since. */
export function Exchange(p: { ticket: Ticket; from: NonNullable<Detail["from_outside"]> }) {
  const { from, ticket } = p;
  return (
    <Section title={t("Whoever sent this")}>
      <p className="muted">
        {from.email ? rich("Sent from outside by {email}. They have a link that shows how it stands.", { email: <bdi key="email">{from.email}</bdi> }) : t("Sent from outside, without an address. They have a link that shows how it stands.")}
      </p>
      {from.said.length > 0 && (
        <ol className="updates exchange">
          {from.said.map((m) => (
            <li key={m.seq}>
              <header>
                {m.by ? <Who id={m.by} /> : <strong>{t("The sender")}</strong>} <Time at={m.at} />
              </header>
              <Said text={m.text} />
            </li>
          ))}
        </ol>
      )}
      <Form key={from.said.length} op="intake.tell" submit={t("Tell them")} input={(f) => ({ ticket: ticket.id, text: String(f.get("text")) })}>
        <TextField name="text" label={t("Message to them")} hint={t("They see this, and nothing else of the ticket but its title and how it stands.")} required rows={3} />
      </Form>
    </Section>
  );
}
