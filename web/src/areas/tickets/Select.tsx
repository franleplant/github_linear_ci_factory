// Changing many tickets at once (PLAN-3). X chooses the ticket the focus is on, and with Shift all
// from the last one chosen to it. The choice stays for the next change, until Escape.
import { X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useAct, useAll, useRead } from "../../api/client";
import type { Brief, Ops } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { FormButton, Keys, Menu, TextField, toast, useMembers } from "../../ui";
import { prefs } from "../../ui/prefs";
import { Choosing } from "./Choose";
import { cycleName, priorities, useFlow } from "./state";

/** What a button changes, and the letter that opens it. */
const Named = (p: { name: string; keys: string }) => (
  <>
    {p.name}
    <Keys keys={p.keys} seen />
  </>
);

type Change = Ops["tickets.apply"]["input"]["changes"][number];
function Bar(p: { team: string; tickets: Brief[]; onClear: () => void }) {
  const { tickets, team } = p;
  const flow = useFlow(team);
  const members = [...useMembers().values()].filter((m) => m.active);
  const cycles = (useRead("cycles.list", { team }, Boolean(flow?.cycles)).data ?? []).filter((c) => !c.ended).toReversed();
  const projects = useAll("projects.list", { team }).data?.items ?? [];
  const labels = useRead("tickets.labels", {}).data ?? [];
  const act = useAct("tickets.apply");
  const n = tickets.length;
  const all = (change: (x: Brief) => Change) =>
    act.mutate(
      { team, changes: tickets.map(change) },
      {
        onSuccess: () => toast({ text: plural(n, { one: "1 ticket changed", other: "{n} tickets changed" }) }),
        // Nothing was changed, so what was chosen stays, to try something else with it.
        onError: (e) => toast({ text: e.refusal.message, problem: true }),
      },
    );
  const set = (more: object) => all((x) => ({ update: { ticket: x.id, ...more } }));
  return (
    <div role="region" className="bulk" aria-label={t("Chosen tickets")} aria-busy={act.isPending}>
      <strong role="status">{plural(n, { one: "1 chosen", other: "{n} chosen" })}</strong>
      <Menu
        label={t("Change status")}
        keys="s"
        button={<Named name={t("Status")} keys="s" />}
        choices={(flow?.statuses ?? []).filter((s) => !["triage", "duplicate", "cancelled"].includes(s.category)).map((s) => ({ name: t(s.name), run: () => all((x) => ({ set_status: { ticket: x.id, status: s.id } })) }))}
      />
      <Menu label={t("Change priority")} keys="p" button={<Named name={t("Priority")} keys="p" />} choices={priorities.map((name, priority) => ({ name, run: () => set({ priority }) }))} />
      <Menu
        label={t("Change assignee")}
        keys="a"
        button={<Named name={t("Assignee")} keys="a" />}
        choices={[{ name: t("Nobody"), run: () => set({ clear: ["assignee"] }) }, ...members.map((m) => ({ name: m.name, ...(m.kind === "agent" ? { note: t("Agent") } : {}), run: () => set({ assignee: m.id }) }))]}
      />
      {projects.length > 0 && (
        <Menu
          label={t("Change project")}
          button={t("Project")}
          choices={[{ name: t("None"), run: () => set({ clear: ["project"] }) }, ...projects.map(({ project }) => ({ name: project.name, run: () => set({ project: project.id }) }))]}
        />
      )}
      {cycles.length > 0 && (
        <Menu label={t("Change cycle")} button={t("Cycle")} choices={[{ name: t("None"), run: () => set({ clear: ["cycle"] }) }, ...cycles.map((c) => ({ name: cycleName(c.id), run: () => set({ cycle: c.id }) }))]} />
      )}
      <FormButton
        op="tickets.apply"
        label={t("Add label")}
        letter="l"
        submit={t("Add label")}
        input={(form) => ({ team, changes: tickets.map((x) => ({ update: { ticket: x.id, labels: [...new Set([...x.labels, String(form.get("label")).trim()])] } })) })}
      >
        <TextField name="label" label={t("Label")} required autoFocus maxLength={50} known={labels.map((l) => l.name)} />
      </FormButton>
      <FormButton
        op="tickets.apply"
        label={t("Cancel tickets")}
        submit={t("Cancel tickets")}
        input={(form) => ({ team, changes: tickets.map((x) => ({ cancel: { ticket: x.id, reason: String(form.get("reason")) } })) })}
        onDone={p.onClear}
      >
        <TextField name="reason" label={t("Why they are not needed")} required autoFocus rows={2} />
      </FormButton>
      <button type="button" className="icon-button" aria-label={t("Choose none")} onClick={p.onClear}>
        <X aria-hidden="true" />
      </button>
    </div>
  );
}

/** From one ticket to another as they stand on the page, across the groups of a list. */
function between(a: string, b: string): string[] {
  const all = [...document.querySelectorAll<HTMLInputElement>("main .choose input")].map((x) => x.dataset.ticket ?? "");
  const [from, to] = [all.indexOf(a), all.indexOf(b)].sort((x, y) => x - y) as [number, number];
  return from < 0 ? [b] : all.slice(from, to + 1);
}

/** Lets tickets in a list be chosen, and changed together. All of them change or none does. */
export function Selecting(p: { team: string; tickets: Brief[]; children: ReactNode }) {
  const [ids, setIds] = useState<Set<string>>(new Set());
  const last = useRef<string>(undefined);
  const toggle = (id: string, range: boolean) => {
    const from = last.current;
    last.current = id;
    setIds((now) => {
      const next = new Set(now);
      if (range && from) for (const x of between(from, id)) next.add(x);
      else if (!next.delete(id)) next.add(id);
      return next;
    });
  };
  // Only what is still on the page, since others may have closed some meanwhile.
  const chosen = p.tickets.filter((x) => ids.has(x.id));
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      const at = document.activeElement;
      // Escape is for what is open above the list first.
      if (e.key === "Escape" && !e.defaultPrevented && !document.querySelector(".overlay:not([data-exiting]), .popover:not([data-exiting])") && !at?.matches("input:not([type=checkbox]), textarea")) return setIds(new Set());
      if (!prefs().letterKeys || e.metaKey || e.ctrlKey || e.altKey || e.key.toLowerCase() !== "x") return;
      if (!at?.matches(".row-main, .choose input")) return;
      const id = at.closest("li")?.querySelector<HTMLInputElement>(".choose input")?.dataset.ticket;
      if (id) toggle(id, e.shiftKey);
    };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  }, []);
  return (
    <Choosing.Provider value={{ ids, toggle }}>
      {p.children}
      {chosen.length > 0 && <Bar team={p.team} tickets={chosen} onClear={() => setIds(new Set())} />}
    </Choosing.Provider>
  );
}
