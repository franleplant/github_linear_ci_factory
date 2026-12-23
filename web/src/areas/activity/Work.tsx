// What takes longer than a request (MCP-12).
import { useState } from "react";
import { useParams } from "react-router";
import { titleOf, useRead } from "../../api/client";
import type { OpName, Work as Lengthy } from "../../api/ops.gen";
import { t } from "../../text";
import { type Mark, type Tone, Act, By, Facts, Loaded, More, Notice, ObjectPage, Reference, Row, Rows, Side, StatusMark, Time } from "../../ui";

const states: Record<Lengthy["state"], { mark: Mark; tone?: Tone; name: string }> = {
  going: { mark: "half", tone: "active", name: t("Going on") },
  finished: { mark: "done", tone: "good", name: t("Finished") },
  cancelled: { mark: "crossed", name: t("Cancelled") },
  failed: { mark: "failed", tone: "bad", name: t("Failed") },
};
export function WorkState(p: { work: Lengthy }) {
  const { mark, tone, name } = states[p.work.state];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
const progress = (w: Lengthy): string => (w.of ? t("{done} of {of}", { done: w.done, of: w.of }) : t("{done} so far", { done: w.done }));
const nameOf = (w: Lengthy): string => titleOf(w.operation as OpName);

export function WorkList() {
  const [after, setAfter] = useState<string[]>([]);
  // The first page says whether there is anything.
  const first = useRead("work.list", {});
  return (
    <Loaded
      read={first}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("Nothing here")}>
            <p>{t("When something takes longer than a moment, such as sending many requests again, you can see here how far it is and stop it.")}</p>
          </Notice>
        )
      }
    >
      {() => (
        <Rows label={t("Lengthy work")}>
          {[undefined, ...after].map((a, i) => (
            <Stretch key={a ?? "first"} after={a} {...(i === after.length ? { onMore: (next: string) => setAfter([...after, next]) } : {})} />
          ))}
        </Rows>
      )}
    </Loaded>
  );
}
function Stretch(p: { after: string | undefined; onMore?: (next: string) => void }) {
  const read = useRead("work.list", p.after ? { after: p.after } : {}, true, (r) => r.items.some((w) => w.state === "going"));
  const next = read.data?.next;
  return (
    <>
      {read.data?.items.map((w) => (
        <Row key={w.id} to={`/activity/work/${w.id}`} title={nameOf(w)} meta={<Time at={w.started} />} status={<WorkState work={w} />} />
      ))}
      {p.onMore && next && (
        <li>
          <More next={next} busy={read.isFetching} onMore={() => p.onMore?.(next)} />
        </li>
      )}
    </>
  );
}

export function OneWork() {
  const { id = "" } = useParams();
  const read = useRead("work.get", { work: id }, true, (w) => w.state === "going");
  return (
    <Loaded read={read}>
      {(w) => (
        <ObjectPage
          subject={`work:${w.id}`}
          title={nameOf(w)}
          crumbs={[
            { name: t("Activity"), to: "/activity" },
            { name: t("Lengthy work"), to: "/activity/work" },
          ]}
          status={<WorkState work={w} />}
          actions={w.state === "going" && <Act op="work.cancel" input={{ work: w.id }} label={t("Cancel")} />}
          side={
            <Side title={t("Details")}>
              <Facts
                facts={[
                  [t("Works on"), <Reference key="on" subject={w.subject} plain />],
                  [t("Started by"), <By key="by" of={{ member: w.by, client: w.client ?? null, run: w.run ?? null }} />],
                  [t("Started"), <Time key="at" at={w.started} />],
                  ...(w.ended ? [[t("Ended"), <Time key="end" at={w.ended} />] as [string, React.ReactNode]] : []),
                ]}
              />
            </Side>
          }
        >
          <div className="how-far">
            <p className="tabular">{progress(w)}</p>
            {w.of ? <progress aria-label={t("How far it is")} max={w.of} value={w.done} /> : null}
            {w.problem && <p>{t(w.problem)}</p>}
            {w.state === "cancelled" && <p className="muted">{t("What was done before it was cancelled stays done.")}</p>}
          </div>
        </ObjectPage>
      )}
    </Loaded>
  );
}
