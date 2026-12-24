// Checks proposed for a repository that has none (CI-1).
import { Check, FileText } from "lucide-react";
import type { ReactNode } from "react";
import { Link, useNavigate } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Loaded, RefusalText, Section } from "../../ui";
import { Convertible } from "./Convert";
import { inPlace } from "./common";

type Proposal = Ops["workflows.propose"]["output"];

function Offer(p: { place: string; of: Proposal; text: string }) {
  const go = useNavigate();
  const save = useAct("workflows.save");
  const start = useAct("workflows.start");
  const reach = [...new Set(p.of.parts.flatMap((x) => x.reach))].sort();
  // Awaited, because this offer goes away as soon as the workflow is there, and its callbacks with it.
  const accept = async () => {
    const w = await save.mutateAsync({ place: p.place, text: p.text, on: true }).catch(() => undefined);
    if (!w) return; // The page says why.
    // The first run shows at once whether they work here. If it cannot start, its page says why.
    const at = await start.mutateAsync({ workflow: w.id }).then(
      (r) => `/workflows/run/${r.id}`,
      () => `/workflows/w/${w.id}`,
    );
    void go(at);
  };
  return (
    <Section title={t("Test each new version of this repository")}>
      <p className="muted">{t("This is what its files say about how to test it. It runs on every push, and for the newest version as soon as you accept.")}</p>
      <ol className="proposed">
        {p.of.parts.map((x) => (
          <li key={x.step}>
            <p>
              <FileText aria-hidden="true" />
              <span>{rich("From {file}, in {image}", { file: <span className="mono">{x.from}</span>, image: <span className="mono">{x.image.replace("docker.io/library/", "")}</span> })}</span>
            </p>
            <pre className="output">{x.commands.join("\n")}</pre>
          </li>
        ))}
      </ol>
      {reach.length > 0 && <p className="small muted">{t("It can reach only {hosts}, to fetch what it needs. It is given no secrets and can change nothing here.", { hosts: reach.join(", ") })}</p>}
      {p.of.without.length > 0 && (
        <p className="small muted">{t("Left out, because they do not say how they are tested: {files}.", { files: p.of.without.join(", ") })}</p>
      )}
      <div className="actions">
        <button type="button" className="button primary" aria-busy={save.isPending || start.isPending} disabled={save.isPending || start.isPending} onClick={accept}>
          <Check aria-hidden="true" />
          {t("Turn on these checks")}
        </button>
        <Link className="button quiet" to={inPlace("/workflows/new", p.place)} state={{ text: p.text }}>
          {t("Change them first")}
        </Link>
      </div>
      <RefusalText error={save.error} />
    </Section>
  );
}

/** Proposes checks if the repository has no workflows, and shows `children` otherwise. */
export function QuickStart(p: { place: string; children: ReactNode }) {
  const read = useRead("workflows.propose", { repo: p.place.replace(/^repo:/, "") });
  return (
    <Loaded read={read}>
      {(x) => (
        <>
          {x.already === 0 && <Convertible place={p.place} />}
          {x.text && x.already === 0 ? <Offer place={p.place} of={x} text={x.text} /> : p.children}
        </>
      )}
    </Loaded>
  );
}
