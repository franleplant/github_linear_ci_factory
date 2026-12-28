// What makes a text worth relying on: what others changed since someone read it, and which person
// said that it is right. Agents change many documents, and a page looks the same after they did.
import { CircleCheck, RotateCcw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { call, useRead } from "../../api/client";
import type { Doc, Ops } from "../../api/ops.gen";
import { fill, plural, rich, t } from "../../text";
import { Act, By, Loaded, StatusMark, Time } from "../../ui";
import { type Hunk, hunksOf } from "./hunks";

type DocDetail = Ops["documents.get"]["output"];
type News = NonNullable<DocDetail["news"]>;

/** Edits that come while someone looks are kept as read together. */
const PAUSE = 1500;
/** More than these would push the text off the screen. */
const FIRST = 5;

/** A person said that it is right as it is now. */
export function StillChecked(p: { by?: Doc["checked"] }) {
  return (
    <StatusMark mark="done" tone="good">
      {p.by ? rich("Checked by {who} {when}", { who: <By key="who" of={p.by.by} />, when: <Time key="when" at={p.by.at} /> }) : t("Checked")}
    </StatusMark>
  );
}

/**
 * What others changed before someone came here, until they looked at it. What is written while they
 * are here they see as it is written, so it counts as read.
 */
export function useNews(d: DocDetail, me: string | undefined): { news: News | undefined; read: () => void; done: () => void } {
  const [behind, setBehind] = useState(d.news ?? undefined);
  const { id, version } = d.document;
  const due = useRef<() => void>(undefined);
  const read = () => {
    if (me) void call("documents.mark_read", { document: id, version }).catch(() => undefined);
  };
  useEffect(() => {
    if (behind || !me) return;
    // They were in another tab meanwhile.
    if (document.visibilityState !== "visible") {
      if (d.news) setBehind(d.news);
      return;
    }
    due.current = read;
    const timer = setTimeout(() => {
      due.current = undefined;
      read();
    }, PAUSE);
    return () => clearTimeout(timer);
  }, [version, me, behind === undefined]);
  // Whoever leaves sooner has seen it, too.
  useEffect(() => () => due.current?.(), []);
  return {
    news: behind,
    read,
    done: () => {
      read();
      setBehind(undefined);
    },
  };
}

function Place(p: { document: Doc; hunk: Hunk; canWrite: boolean }) {
  const { hunk } = p;
  return (
    <li>
      {hunk.under && (
        <p className="muted small" dir="auto">
          {hunk.under}
        </p>
      )}
      <div className="compared" dir="auto">
        {hunk.parts.map((x, n) => {
          const key = `${n} ${x.fate}`;
          return x.fate === "added" ? <ins key={key}>{x.text}</ins> : x.fate === "removed" ? <del key={key}>{x.text}</del> : <span key={key}>{x.text}</span>;
        })}
      </div>
      {p.canWrite && <Act op="documents.type" input={{ document: p.document.id, version: p.document.version, puts: hunk.back }} label={t("Put this back")} icon={RotateCcw} {...(hunk.under ? { of: hunk.under } : {})} />}
    </li>
  );
}

/** Each place that is different from an earlier version. */
function Different(p: { document: Doc; from: number; canWrite: boolean }) {
  const read = useRead("documents.compare", { document: p.document.id, from: p.from, to: p.document.version });
  const [all, setAll] = useState(false);
  return (
    <Loaded read={read}>
      {(runs) => {
        const hunks = hunksOf(runs);
        if (hunks.length === 0) return <p>{t("It says the same as before.")}</p>;
        return (
          <>
            <ol className="changed-places" aria-label={t("What changed")}>
              {hunks.slice(0, all ? undefined : FIRST).map((h, n) => (
                <Place key={`${n} ${h.back[0]?.at}`} document={p.document} hunk={h} canWrite={p.canWrite} />
              ))}
            </ol>
            {!all && hunks.length > FIRST && (
              <button type="button" className="button quiet" onClick={() => setAll(true)}>
                {plural(hunks.length - FIRST, { one: "Show 1 more place", other: "Show {n} more places" })}
              </button>
            )}
          </>
        );
      }}
    </Loaded>
  );
}

/** Says with their name that the text is right as it is now. */
export function Right(p: { document: Doc; onDone?: () => void }) {
  return <Act op="documents.check" input={{ document: p.document.id, version: p.document.version, right: true }} label={t("This is right")} icon={CircleCheck} done={t("Readers and agents see that you checked it")} onDone={() => p.onDone?.()} />;
}

/** One line above the text that opens: who changed it since someone read it, or since it was checked. */
export function Since(p: { detail: DocDetail; news: News | undefined; person: boolean; onRead: () => void; onDone: () => void }) {
  const { document: d, can_write: canWrite } = p.detail;
  const [open, setOpen] = useState(false);
  const old = d.checked && d.checked.version < d.version ? d.checked : undefined;
  // Whoever checked it is told of what came later the same way, by the version they had read.
  const news = p.news;
  if (!news && !old) return null;
  const from = news ? news.from : (old?.version ?? 0);
  const [who] = news?.by ?? [];
  const press = () => {
    if (!open) p.onRead();
    else if (news) p.onDone();
    setOpen(!open);
  };
  const others = (news?.by.length ?? 1) - 1;
  return (
    <section className="since" aria-label={t("Changed since")}>
      <div className="since-line">
        <p>
          {news && who
            ? others > 0
              ? fill(plural(others, { one: "{who} and 1 other changed this. You last read it {when}.", other: "{who} and {n} others changed this. You last read it {when}." }, { who: "{who}", when: "{when}" }), { who: <By key="who" of={who} />, when: <Time key="when" at={news.read_at} /> })
              : rich("{who} changed this. You last read it {when}.", { who: <By key="who" of={who} />, when: <Time key="when" at={news.read_at} /> })
            : old && rich("{who} checked this {when}, and it was changed later.", { who: <By key="who" of={old.by} />, when: <Time key="when" at={old.at} /> })}
        </p>
        <button type="button" className="button" aria-expanded={open} onClick={press}>
          {open ? t("Close") : t("See what changed")}
        </button>
      </div>
      {open && (
        <>
          <Different document={d} from={from} canWrite={canWrite} />
          {canWrite && p.person && (
            <p className="actions">
              <Right document={d} onDone={p.onDone} />
            </p>
          )}
        </>
      )}
    </section>
  );
}
