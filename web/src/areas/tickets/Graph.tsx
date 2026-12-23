// What waits on what, drawn from what can start now to what comes last (TKT-8).
import { Link } from "react-router";
import { type Refused, useStart } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Menu, Notice, Section, toast } from "../../ui";
import { State } from "./state";

type TicketGraph = Ops["views.graph"]["output"];

const [WIDE, HIGH, GAP, ROW] = [232, 76, 56, 92];

/** Each ticket's place: as far along as the longest way to it, and near what it waits on. */
export function layOut(graph: TicketGraph): { at: Map<string, { column: number; row: number }>; columns: number; rows: number } {
  const nodes = new Map(graph.nodes.map((n) => [n.ticket.id, n]));
  const column = new Map<string, number>();
  const columnOf = (id: string): number => {
    const known = column.get(id);
    if (known !== undefined) return known;
    column.set(id, 0);
    const before = nodes.get(id)?.waits_on ?? [];
    const c = before.length ? 1 + Math.max(...before.map(columnOf)) : 0;
    column.set(id, c);
    return c;
  };
  for (const id of nodes.keys()) columnOf(id);
  const at = new Map<string, { column: number; row: number }>();
  const columns = Math.max(0, ...column.values()) + 1;
  const chain = new Set(graph.chain);
  let rows = 0;
  for (let c = 0; c < columns; c++) {
    const here = [...nodes.values()].filter((n) => column.get(n.ticket.id) === c);
    const middle = (id: string): number => {
      const before = (nodes.get(id)?.waits_on ?? []).map((b) => at.get(b)?.row ?? 0);
      return before.length ? before.reduce((a, b) => a + b, 0) / before.length : 0;
    };
    // The longest chain runs along the top.
    here.sort((a, b) => Number(chain.has(b.ticket.id)) - Number(chain.has(a.ticket.id)) || middle(a.ticket.id) - middle(b.ticket.id));
    here.forEach((n, row) => at.set(n.ticket.id, { column: c, row }));
    rows = Math.max(rows, here.length);
  }
  return { at, columns, rows };
}

export function Graph(p: { graph: TicketGraph }) {
  const start = useStart();
  const unlink = (ticket: string, other: string) => {
    const input = { ticket, other, kind: "blocked_by" as const };
    const problem = (e: Refused) => toast({ text: e.refusal.message, problem: true });
    start("tickets.unlink", input).then(() => toast({ text: t("Link removed"), undo: () => void start("tickets.link", input).catch(problem) }), problem);
  };
  const loose = new Set(p.graph.nodes.filter((n) => n.waits_on.length === 0 && !p.graph.nodes.some((o) => o.waits_on.includes(n.ticket.id))).map((n) => n.ticket.id));
  const graph = { ...p.graph, nodes: p.graph.nodes.filter((n) => !loose.has(n.ticket.id)) };
  if (graph.nodes.length === 0)
    return (
      <Notice title={t("Nothing waits on anything")}>
        <p>{t("All of this can be worked on at the same time. Link tickets that wait on others to see the order here.")}</p>
      </Notice>
    );
  const { at, columns, rows } = layOut(graph);
  const x = (c: number): number => c * (WIDE + GAP);
  const y = (r: number): number => r * ROW;
  const next = new Map(graph.chain.map((id, i) => [id, graph.chain[i + 1]]));
  const title = new Map(graph.nodes.map((n) => [n.ticket.id, n.ticket.title]));
  const edges = graph.nodes.flatMap((n) => n.waits_on.map((from) => ({ from, to: n.ticket.id, main: next.get(from) === n.ticket.id })));
  return (
    <>
      <section className="graph" aria-label={t("What waits on what")} tabIndex={0}>
        <div className="graph-paper" style={{ inlineSize: x(columns) - GAP, blockSize: y(rows) }}>
          <svg aria-hidden="true" width={x(columns) - GAP} height={y(rows)}>
            {edges.map((e) => {
              const [a, b] = [at.get(e.from), at.get(e.to)];
              if (!a || !b) return null;
              const [x1, y1, x2, y2] = [x(a.column) + WIDE, y(a.row) + HIGH / 2, x(b.column), y(b.row) + HIGH / 2];
              return <path key={`${e.from} ${e.to}`} data-main={e.main} d={`M${x1} ${y1}C${x1 + GAP / 2} ${y1} ${x2 - GAP / 2} ${y2} ${x2} ${y2}`} />;
            })}
          </svg>
          <ul>
            {graph.nodes
              .toSorted((a, b) => {
                const [i, j] = [at.get(a.ticket.id), at.get(b.ticket.id)];
                return (i?.column ?? 0) - (j?.column ?? 0) || (i?.row ?? 0) - (j?.row ?? 0);
              })
              .map((n) => {
                const place = at.get(n.ticket.id) ?? { column: 0, row: 0 };
                return (
                  <li key={n.ticket.id} className="graph-node" data-main={graph.chain.includes(n.ticket.id)} style={{ insetInlineStart: x(place.column), insetBlockStart: y(place.row), inlineSize: WIDE, blockSize: HIGH }}>
                    <Link to={`/tickets/t/${n.ticket.id}`} title={n.ticket.title} dir="auto">
                      {n.ticket.title}
                    </Link>
                    <span className="graph-facts">
                      <State ticket={n.ticket} />
                      {n.unblocks.length > 0 && <span className="muted">{plural(n.unblocks.length, { one: "Unblocks 1", other: "Unblocks {n}" })}</span>}
                      {n.elsewhere > 0 && <span className="muted">{plural(n.elsewhere, { one: "Waits on 1 elsewhere", other: "Waits on {n} elsewhere" })}</span>}
                    </span>
                    {n.waits_on.length > 0 && (
                      <Menu
                        label={t("Links of {title}", { title: n.ticket.title })}
                        choices={n.waits_on.map((on) => ({ name: t("Stop waiting on {title}", { title: title.get(on) ?? on }), run: () => unlink(n.ticket.id, on) }))}
                      />
                    )}
                    <span className="unseen">{n.waits_on.length > 0 && t("Waits on {tickets}.", { tickets: n.waits_on.map((id) => title.get(id) ?? id).join(", ") })}</span>
                  </li>
                );
              })}
          </ul>
        </div>
      </section>
      {graph.chain.length > 1 && (
        <Section title={t("The longest chain")}>
          <p className="muted">{t("This has to be done one after another, so it says how soon everything can be done. Its work adds up to {n}.", { n: graph.length })}</p>
          <ol className="chain">
            {graph.chain.map((id) => (
              <li key={id}>
                <Link to={`/tickets/t/${id}`} dir="auto">
                  {title.get(id) ?? id}
                </Link>
              </li>
            ))}
          </ol>
        </Section>
      )}
      {loose.size > 0 && <p className="muted">{plural(loose.size, { one: "1 ticket is not shown, because it waits on nothing and nothing waits on it.", other: "{n} tickets are not shown, because they wait on nothing and nothing waits on them." })}</p>}
    </>
  );
}
