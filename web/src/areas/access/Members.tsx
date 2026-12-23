import { useRead } from "../../api/client";
import type { Member } from "../../api/ops.gen";
import { Loaded } from "../../ui";
import "../tickets/tickets.css";

/** Member names by identifier, for showing who did what. */
export function useNames(): (id: string) => string {
  const members = useRead("access.members", {});
  const names = new Map(members.data?.items.map((m) => [m.id, m.name]));
  return (id) => names.get(id) ?? "Someone";
}

function describe(m: Member, name: (id: string) => string): string {
  if (m.kind === "person") return `Person, ${m.role}`;
  const by = m.sponsor && ("member" in m.sponsor ? name(m.sponsor.member) : `the ${m.sponsor.team} team`);
  return `Agent, sponsored by ${by ?? "no one"}`;
}

export function Members() {
  const members = useRead("access.members", {});
  const name = useNames();
  return (
    <div className="page">
      <header>
        <h1>Members</h1>
      </header>
      <Loaded read={members}>
        {(page) => (
          <ul className="rows">
            {page.items.map((m) => (
              <li key={m.id} className="row plain">
                <span>{m.name}</span>
                <span className="muted small">{describe(m, name)}</span>
              </li>
            ))}
          </ul>
        )}
      </Loaded>
    </div>
  );
}
