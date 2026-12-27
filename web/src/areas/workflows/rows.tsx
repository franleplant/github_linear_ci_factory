// Lists of runs.
import { type ReactNode, useState } from "react";
import { useRead } from "../../api/client";
import type { Run } from "../../api/ops.gen";
import { t } from "../../text";
import { Loaded, More, Row, Rows, RunMark, Tag, Time, WishMark, useGlance, useRunFlags } from "../../ui";
import { Cause, Commit, PlaceName, Took, Untrusted } from "./common";

/** What a run is about, in words. On the page of its workflow, its own name says nothing new. */
function useAbout(run: Run, workflow: string | undefined): string | undefined {
  const subject = (run.cause.event as { subject?: string } | null)?.subject ?? "";
  const wanted = run.name === workflow && /^(ticket|pull):/.test(subject);
  return useGlance(wanted ? subject : "").data?.title;
}
function RunRow(p: { run: Run; flags: ReturnType<typeof useRunFlags>; place?: boolean | undefined; workflow?: string | undefined }) {
  const { run: r, flags } = p;
  const about = useAbout(r, p.workflow);
  return (
    <Row
      to={`/workflows/run/${r.id}`}
      title={about ?? r.name}
      lead={<span className="workflows-lead"><RunMark run={r} flags={flags} /></span>}
      meta={
        <span className="run-columns" data-place={p.place ? "" : undefined}>
          <span className="run-cause">
            {!about && <Cause run={r} brief />}
            {!r.ended_at && <WishMark subject={`run:${r.id}`} />}
            {r.untrusted && <Untrusted />}
            {r.edited && <Tag>{t("Changed on its branch")}</Tag>}
          </span>
          <span className="run-commit">{r.contents && <Commit id={r.contents.commit} />}</span>
          {p.place && (
            <span className="run-place">
              <PlaceName scope={r.place} />
            </span>
          )}
          <span className="run-took">{r.started_at && <Took from={r.started_at} to={r.ended_at} />}</span>
          <Time at={r.created_at} style="age" />
        </span>
      }
    />
  );
}

/** One line for each run, saying what it was about before anything else. */
export function RunRows(p: { runs: Run[]; label: string; place?: boolean; /** On the page of the workflow with this name. */ workflow?: string | undefined }) {
  const flags = useRunFlags(p.runs);
  return (
    <Rows label={p.label}>
      {p.runs.map((r) => (
        <RunRow key={r.id} run={r} flags={flags} place={p.place} workflow={p.workflow} />
      ))}
    </Rows>
  );
}

/** Pages of runs, one under the other. Each stays current by itself. */
export function RunPages(p: { workflow?: string; name?: string; place?: string | undefined; empty: ReactNode }) {
  const [after, setAfter] = useState<(string | undefined)[]>([undefined]);
  return (
    <>
      {after.map((a, i) => (
        <OnePage key={a ?? "first"} {...p} after={a} {...(i === after.length - 1 ? { onMore: (next: string) => setAfter([...after, next]) } : {})} />
      ))}
    </>
  );
}
function OnePage(p: { workflow?: string; name?: string; place?: string | undefined; after: string | undefined; empty: ReactNode; onMore?: (next: string) => void }) {
  const read = useRead("runs.list", { ...(p.workflow ? { workflow: p.workflow } : {}), ...(p.place ? { place: p.place } : {}), ...(p.after ? { after: p.after } : {}) });
  return (
    <Loaded read={read}>
      {(r) => (
        <>
          {r.items.length > 0 ? <RunRows label={t("Runs")} runs={r.items} place={!p.workflow && !p.place} workflow={p.name} /> : !p.after && p.empty}
          {p.onMore && <More next={r.next} busy={read.isFetching} onMore={() => r.next && p.onMore?.(r.next)} />}
        </>
      )}
    </Loaded>
  );
}
