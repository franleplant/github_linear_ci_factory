import { Plus } from "lucide-react";
import { Route, Routes, useLocation, useNavigate, useParams } from "react-router";
import { useRead, useAct } from "../../api/client";
import type { Ticket } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, Facts, FormButton, Loaded, Notice, ObjectPage, Page, Picker, RefusalText, Row, Rows, Said, Section, SelectField, Side, StatusMark, Tabs, TextField, Time, Who, useNames } from "../../ui";

const priorities = [t("Urgent"), t("High"), t("Normal"), t("Low"), t("Lowest")];

const states = {
  backlog: ["dashed", t("Backlog")],
  not_started: ["empty", t("Not started")],
  in_progress: ["half", t("In progress")],
  done: ["done", t("Done")],
  cancelled: ["crossed", t("Cancelled")],
} as const;

export function State(p: { ticket: Ticket }) {
  const name = useNames();
  const { status, hold } = p.ticket;
  if (hold)
    return (
      <StatusMark mark="half" tone="active">
        {t("In progress, {name}", { name: name(hold.holder) })}
      </StatusMark>
    );
  const [mark, word] = states[status];
  return (
    <StatusMark mark={mark} {...(status === "done" ? { tone: "good" as const } : {})}>
      {word}
    </StatusMark>
  );
}

function TicketRows(p: { label: string; tickets: Ticket[] }) {
  return (
    <Rows label={p.label}>
      {p.tickets.map((x) => (
        <Row key={x.id} id={x.id} title={x.title} to={`/tickets/t/${x.id}`} status={<State ticket={x} />} />
      ))}
    </Rows>
  );
}

function NewTicket(p: { team: string }) {
  const go = useNavigate();
  return (
    <FormButton
      op="tickets.create"
      primary
      icon={<Plus aria-hidden="true" />}
      submit={t("Create ticket")}
      input={(form) => ({
        team: p.team,
        title: String(form.get("title")),
        description: String(form.get("description")),
        priority: Number(form.get("priority")),
      })}
      onDone={(x) => void go(`/tickets/t/${x.id}`)}
    >
      <TextField name="title" label={t("Title")} required maxLength={500} autoFocus />
      <TextField name="description" label={t("Description")} rows={5} />
      <SelectField name="priority" label={t("Priority")} defaultValue="2" options={priorities.map((name, i) => ({ value: String(i), name }))} />
    </FormButton>
  );
}

const empty: Record<string, string> = {
  "": t("Nothing is ready. Work that waits on something, or that someone holds, is under Open."),
  open: t("There is no open work. Add a ticket when something needs doing."),
  finished: t("Nothing has been finished yet. Tickets come here when they are done or cancelled."),
};

function List(p: { team: string }) {
  const at = useLocation().pathname.split("/")[2] ?? "";
  const ready = useRead("tickets.ready", { team: p.team, limit: 100 }, at === "");
  const list = useRead("tickets.list", { team: p.team, finished: at === "finished" }, at !== "");
  const show = (tickets: Ticket[]) =>
    tickets.length ? (
      <TicketRows label={t("Tickets")} tickets={tickets} />
    ) : (
      <Notice title={t("Nothing here")}>
        <p>{empty[at]}</p>
      </Notice>
    );
  return (
    <Page
      title={t("Tickets")}
      actions={<NewTicket team={p.team} />}
      tabs={
        <Tabs
          label={t("Which tickets")}
          at={at ? `/tickets/${at}` : "/tickets"}
          tabs={[
            { to: "/tickets", name: t("Ready") },
            { to: "/tickets/open", name: t("Open") },
            { to: "/tickets/finished", name: t("Finished") },
          ]}
        />
      }
    >
      {at === "" ? <Loaded read={ready}>{(r) => show(r.tickets)}</Loaded> : <Loaded read={list}>{(r) => show(r.items)}</Loaded>}
    </Page>
  );
}

function AddBlocker(p: { ticket: Ticket }) {
  const link = useAct("tickets.link");
  const open = useRead("tickets.list", { team: p.ticket.team });
  const others = open.data?.items.filter((x) => x.id !== p.ticket.id) ?? [];
  return (
    <div>
      <Picker
        label={t("Wait on another ticket")}
        busy={link.isPending}
        options={others.map((x) => ({ value: x.id, name: x.title, note: x.id }))}
        onPick={(other) => link.mutate({ ticket: p.ticket.id, kind: "blocked_by", other })}
      />
      <RefusalText error={link.error} />
    </div>
  );
}

function One() {
  const { id = "" } = useParams();
  const read = useRead("tickets.get", { ticket: id });
  const me = useRead("access.me", {});
  return (
    <Loaded read={read}>
      {({ ticket: x, blocked_by, blocks, children }) => {
        const mine = x.hold && x.hold.holder === me.data?.id ? x.hold.epoch : undefined;
        const finished = x.status === "done" || x.status === "cancelled";
        const related: [string, Ticket[]][] = [
          [t("Waits on"), blocked_by],
          [t("Holds up"), blocks],
          [t("Parts"), children],
        ];
        return (
          <ObjectPage
            subject={`ticket:${x.id}`}
            title={x.title}
            crumbs={[{ name: t("Tickets"), to: "/tickets" }]}
            status={<State ticket={x} />}
            actions={
              <>
                {!finished && (
                  <Act
                    op="tickets.cancel"
                    input={{ ticket: x.id, epoch: mine ?? null }}
                    label={t("Cancel")}
                    done={t("Ticket cancelled")}
                    undo={() => ({ op: "tickets.reopen", input: { ticket: x.id } })}
                  />
                )}
                {mine !== undefined && <Act op="tickets.release" input={{ ticket: x.id, epoch: mine }} />}
                {mine !== undefined && <Act op="tickets.finish" input={{ ticket: x.id, epoch: mine }} primary />}
                {x.status === "not_started" && <Act op="tickets.claim" input={{ ticket: x.id }} primary />}
                {finished && <Act op="tickets.reopen" input={{ ticket: x.id }} />}
              </>
            }
            side={
              <Side title={t("Details")}>
                <Facts
                  facts={[
                    [t("Priority"), priorities[x.priority]],
                    [t("Added by"), <Who key="who" id={x.created_by} />],
                    [t("Added"), <Time key="when" at={x.created_at} />],
                  ]}
                />
                {!finished && <AddBlocker ticket={x} />}
              </Side>
            }
          >
            {x.description ? <Said text={x.description} /> : <p className="muted">{t("No description.")}</p>}
            {related.map(
              ([title, tickets]) =>
                tickets.length > 0 && (
                  <Section key={title} title={title}>
                    <TicketRows label={title} tickets={tickets} />
                  </Section>
                ),
            )}
          </ObjectPage>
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
            <Page title={t("Tickets")}>
              <Notice title={t("No team yet")}>
                <p>{t("Tickets belong to a team. Create the first one.")}</p>
                <Act op="access.create_team" input={{ name: "Core", handle: "core" }} label={t("Create the Core team")} primary />
              </Notice>
            </Page>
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
