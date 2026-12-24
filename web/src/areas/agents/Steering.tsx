// One action that steered the work of many agents (FAC-34), for whoever is asked to agree to it.
import { useParams } from "react-router";
import { useRead } from "../../api/client";
import { t } from "../../text";
import { Loaded, Page, SteeringCard } from "../../ui";

export function OneSteering() {
  const { id = "" } = useParams();
  const read = useRead("fleet.steering", { steering: id });
  return (
    <Page title={t("Steered agent work")} crumbs={[{ name: t("Agents"), to: "/agents/all" }]}>
      <Loaded read={read}>{(x) => <SteeringCard x={x} named />}</Loaded>
    </Page>
  );
}
