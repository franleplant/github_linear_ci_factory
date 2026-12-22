import { type FormEvent, useEffect, useState } from "react";
import { Link, Route, Routes, useLocation, useNavigate, useParams } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { Ticket } from "../../api/ops.gen";
import { Act, Dialog, Loaded, Notice, RefusalText, StatusMark } from "../../ui";
import { useNames } from "../access/Members";
import "./tickets.css";

const priorities = ["Urgent", "High", "Normal", "Low", "Lowest"];

function State(p: { ticket: Ticket }) {
  const name = useNames();
  const { status, hold } = p.ticket;
  if (hold) return <StatusMark mark="half" tone="active">{`In progress, ${name(hold.holder)}`}</StatusMark>;
  const [mark, word] = (
    {
      backlog: ["dashed", "Backlog"],
      not_started: ["empty", "Not started"],
      in_progress: ["half", "In progress"],
      done: ["done", "Done"],
      cancelled: ["crossed", "Cancelled"],
    } as const
  )[status];
  return <StatusMark mark={mark}>{word}</StatusMark>;
}

function Rows(p: { tickets: Ticket[] }) {
  return (
    <ul className="rows">
      {p.tickets.map((t) => (
        <li key={t.id}>
          <Link className="row" to={`/tickets/t/${t.id}`}>
            <span className="mono muted">{t.id}</span>
            <span className="name">{t.title}</span>
            <State ticket={t} />
          </Link>
        </li>
      ))}
    </ul>
  );
}

function NewTicket(p: { team: string }) {
  const [open, setOpen] = useState(false);
  const create = useAct("tickets.create");
  const go = useNavigate();
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && e.target.matches("input, textarea, select");
      if (e.key === "c" && !typing && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        setOpen(true);
      }
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
  const submit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    const input = {
      team: p.team,
      title: String(form.get("title")),
      description: String(form.get("description")),
      priority: Number(form.get("priority")),
    };
    create.mutate(input, {
      onSuccess: (t) => {
        setOpen(false);
        void go(`/tickets/t/${t.id}`);
      },
    });
  };
  return (
    <>
      <button type="button" className="button primary" onClick={() => setOpen(true)}>
        New ticket <kbd className="mono">C</kbd>
      </button>
      <Dialog open={open} label="New ticket" onClose={() => setOpen(false)}>
        <form onSubmit={submit}>
          <h2>New ticket</h2>
          <label className="field">
            <span>Title</span>
            <input name="title" required maxLength={500} autoFocus />
          </label>
          <label className="field">
            <span>Description</span>
            <textarea name="description" rows={5} />
          </label>
          <label className="field">
            <span>Priority</span>
            <select name="priority" defaultValue="2">
              {priorities.map((n, i) => (
                <option key={n} value={i}>
                  {n}
                </option>
              ))}
            </select>
          </label>
          <RefusalText error={create.error} />
          <div className="end">
            <button type="button" className="button" onClick={() => setOpen(false)}>
              Close
            </button>
            <button type="submit" className="button primary" disabled={create.isPending}>
              Create ticket
            </button>
          </div>
        </form>
      </Dialog>
    </>
  );
}

const tabs = [
  { path: "", name: "Ready" },
  { path: "open", name: "Open" },
  { path: "finished", name: "Finished" },
];

function List(p: { team: string }) {
  const at = useLocation().pathname.split("/")[2] ?? "";
  const ready = useRead("tickets.ready", { team: p.team, limit: 100 }, at === "");
  const list = useRead("tickets.list", { team: p.team, finished: at === "finished" }, at !== "");
  const empty = {
    "": "Nothing is ready. Work that waits on something, or that someone holds, is under Open.",
    open: "There is no open work.",
    finished: "Nothing has been finished yet.",
  }[at];
  const show = (tickets: Ticket[]) => (tickets.length ? <Rows tickets={tickets} /> : <Notice title="Empty">{empty}</Notice>);
  return (
    <div className="page">
      <header>
        <h1>Tickets</h1>
        <NewTicket team={p.team} />
      </header>
      <nav className="tabs" aria-label="Which tickets">
        {tabs.map((t) => (
          <Link key={t.path} to={`/tickets/${t.path}`} aria-current={t.path === at ? "page" : undefined}>
            {t.name}
          </Link>
        ))}
      </nav>
      {at === "" ? <Loaded read={ready}>{(r) => show(r.tickets)}</Loaded> : <Loaded read={list}>{(r) => show(r.items)}</Loaded>}
    </div>
  );
}

function AddBlocker(p: { ticket: Ticket }) {
  const link = useAct("tickets.link");
  const open = useRead("tickets.list", { team: p.ticket.team });
  return (
    <label className="field">
      <span>Wait on another ticket</span>
      <select
        value=""
        onChange={(e) => link.mutate({ ticket: p.ticket.id, kind: "blocked_by", other: e.target.value })}
        disabled={link.isPending}
      >
        <option value="">Choose a ticket</option>
        {open.data?.items
          .filter((t) => t.id !== p.ticket.id)
          .map((t) => (
            <option key={t.id} value={t.id}>
              {t.title}
            </option>
          ))}
      </select>
      <RefusalText error={link.error} />
    </label>
  );
}

function One() {
  const { id = "" } = useParams();
  const read = useRead("tickets.get", { ticket: id });
  const me = useRead("access.me", {});
  return (
    <Loaded read={read}>
      {({ ticket: t, blocked_by, blocks, children }) => {
        const mine = t.hold && t.hold.holder === me.data?.id ? t.hold.epoch : undefined;
        const finished = t.status === "done" || t.status === "cancelled";
        return (
          <article className="page ticket">
            <div>
              <Link to="/tickets/" className="muted small">
                Tickets
              </Link>
              <h1>{t.title}</h1>
            </div>
            <p className="facts">
              <State ticket={t} />
              <span className="mono muted">{t.id}</span>
              <span className="muted small">{priorities[t.priority]} priority</span>
            </p>
            <div className="actions">
              {t.status === "not_started" && <Act op="tickets.claim" input={{ ticket: t.id }} primary />}
              {mine !== undefined && <Act op="tickets.finish" input={{ ticket: t.id, epoch: mine }} primary />}
              {mine !== undefined && <Act op="tickets.release" input={{ ticket: t.id, epoch: mine }} />}
              {!finished && <Act op="tickets.cancel" input={{ ticket: t.id, epoch: mine ?? null }} label="Cancel" />}
              {finished && <Act op="tickets.reopen" input={{ ticket: t.id }} />}
            </div>
            {t.description && <p className="text">{t.description}</p>}
            {blocked_by.length > 0 && (
              <section>
                <h2>Waits on</h2>
                <Rows tickets={blocked_by} />
              </section>
            )}
            {blocks.length > 0 && (
              <section>
                <h2>Holds up</h2>
                <Rows tickets={blocks} />
              </section>
            )}
            {children.length > 0 && (
              <section>
                <h2>Parts</h2>
                <Rows tickets={children} />
              </section>
            )}
            {!finished && <AddBlocker ticket={t} />}
          </article>
        );
      }}
    </Loaded>
  );
}

export function Tickets() {
  const teams = useRead("access.teams", {});
  return (
    <Loaded read={teams}>
      {(page) => {
        const team = page.items[0]?.scope.slice("team:".length);
        if (!team)
          return (
            <Notice title="No team yet">
              <p>Tickets belong to a team. Create the first one.</p>
              <Act op="access.create_team" input={{ name: "Core", handle: "core" }} label="Create the Core team" primary />
            </Notice>
          );
        return (
          <Routes>
            <Route path="t/:id" element={<One />} />
            <Route path="*" element={<List team={team} />} />
          </Routes>
        );
      }}
    </Loaded>
  );
}
