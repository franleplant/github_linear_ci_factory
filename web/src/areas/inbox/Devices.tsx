// The browsers and phones that alert someone while Plumbline is closed (NAV-17).
import { BellOff, BellRing } from "lucide-react";
import { useState } from "react";
import { useRead } from "../../api/client";
import { shortDate, t } from "../../text";
import { Act, Loaded, Section, Tag } from "../../ui";
import { alertHere, canAlert, isHere, noLongerHere } from "./closed";

export function Devices() {
  const read = useRead("inbox.devices", {});
  return (
    <Section title={t("While Plumbline is closed")}>
      <p className="muted">{t("A phone or computer can alert you when no tab is open, about what is ticked under Browser. A decision with two options can be answered right from the alert, where the device shows buttons.")}</p>
      <Loaded read={read}>
        {({ items, public_key: key }) => (
          <>
            {items.length > 0 && (
              <ul className="inbox-devices" aria-label={t("Browsers that alert you")}>
                {items.map((d) => (
                  <li key={d.id}>
                    <span>
                      <bdi>{d.name}</bdi> {isHere(d.id) && <Tag>{t("This one")}</Tag>} <span className="muted small">{t("since {day}", { day: shortDate(d.added) })}</span>
                    </span>
                    <Act op="inbox.remove_device" input={{ device: d.id }} label={t("Stop alerts")} of={d.name} icon={BellOff} compact done={t("It no longer alerts you.")} onDone={() => isHere(d.id) && noLongerHere()} />
                  </li>
                ))}
              </ul>
            )}
            {!key ? <p className="muted">{t("This installation sends no alerts.")}</p> : !items.some((d) => isHere(d.id)) && <Here publicKey={key} />}
          </>
        )}
      </Loaded>
    </Section>
  );
}

function Here(p: { publicKey: string }) {
  const [state, setState] = useState<"" | "asking" | "refused" | "failed">("");
  if (!canAlert) return <p className="muted">{t("This browser cannot do it as it is. On an iPhone or iPad, choose Add to Home Screen in the Share menu, and open Plumbline from there.")}</p>;
  const press = async () => {
    setState("asking");
    // The browser says no more than that it failed, such as when it has no such service.
    setState(await alertHere(p.publicKey).then((yes) => (yes ? "" : "refused"), () => "failed"));
  };
  return (
    <>
      <p>
        <button type="button" className="button" disabled={state === "asking"} onClick={() => void press()}>
          <BellRing aria-hidden="true" />
          {t("Alert me on this device")}
        </button>
      </p>
      {state === "refused" && <p role="alert">{t("This browser was told not to show notifications from Plumbline. Allow them in its settings for this site.")}</p>}
      {state === "failed" && <p role="alert">{t("This browser did not accept alerts. Some have to be told to in their settings, and private windows never do.")}</p>}
    </>
  );
}
