// What someone in a team can begin with now: nobody has it, and nothing holds it up.
import { Link } from "react-router";
import { useRead } from "../../api/client";
import { rich, t } from "../../text";
import { Row, Rows, Section, useTeams } from "../../ui";

const SHOWN = 3;

/** `named` says whose they are, where that is not clear from the page. */
export function FreeToTake(p: { team: string; named?: boolean }) {
  const teams = useTeams();
  const all = useRead("tickets.ready", { team: p.team, limit: SHOWN }).data?.tickets;
  if (!all || all.length === 0) return null;
  const title = p.named ? t("Free to take in {team}", { team: teams.get(p.team) ?? p.team }) : t("Free to take");
  return (
    <Section title={title}>
      <Rows label={title}>
        {all.map((x) => (
          <Row key={x.id} to={`/tickets/t/${x.id}`} id={x.id} title={x.title} />
        ))}
      </Rows>
      <p className="muted">
        {rich("The most urgent first. {all}", { all: <Link key="all" to={`/tickets/${p.team}`}>{t("All tickets of the team")}</Link> })}
      </p>
    </Section>
  );
}
