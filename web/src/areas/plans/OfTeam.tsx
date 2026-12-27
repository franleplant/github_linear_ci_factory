// What a team works toward, on its own page.
import { Link } from "react-router";
import { useRead } from "../../api/client";
import { t } from "../../text";
import { Row, Rows, Section } from "../../ui";
import { Standing, isOver } from "./state";

const SHOWN = 5;

export function WorksToward(p: { team: string }) {
  // The first page is more than is shown.
  const all = useRead("projects.list", { team: p.team }).data?.items;
  if (!all || all.length === 0) return null;
  return (
    <Section title={t("Works toward")}>
      <Rows label={t("Works toward")}>
        {all.slice(0, SHOWN).map((x) => (
          <Row key={x.project.id} to={`/plans/p/${x.project.id}`} title={x.project.name} status={<Standing now={x.now} over={isOver(x.project)} />} />
        ))}
      </Rows>
      {all.length > SHOWN && (
        <p>
          <Link to="/plans/projects">{t("All projects")}</Link>
        </p>
      )}
    </Section>
  );
}
