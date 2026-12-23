// Where a file came from (CI-11): found by the file itself, which stays on this computer.
import { Download, FileSearch } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { t } from "../../text";
import { Copyable, Facts, Loaded, Notice, Page, Reference, Section, StatusMark, Tag, Time } from "../../ui";
import { Commit } from "./common";

type Stated = Ops["origin.find"]["output"]["items"][number];
type From = { uri: string; name?: string; digest: Record<string, string> };
type Predicate = {
  buildDefinition: {
    externalParameters: { workflow: { id: string; version: number; path?: string | null }; event: { subject?: string | null }; step: string; command?: string | null };
    internalParameters: { untrusted: boolean; test: boolean; secrets: string[] };
    resolvedDependencies: From[];
  };
  runDetails: { builder: { id: string } };
};

async function hashOf(file: File): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function save(name: string, text: string) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type: "application/json" }));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

/** The last part of an address such as `urn:forge:acme:repo:k3f9`. */
const last = (uri: string): string => uri.slice(uri.lastIndexOf(":") + 1);

function Statement(p: { of: Stated }) {
  const s = p.of;
  const said = s.statement?.predicate as Predicate | undefined;
  const { buildDefinition: made, runDetails } = said ?? {};
  const from = made?.resolvedDependencies ?? [];
  const code = from.find((x) => x.digest.gitCommit);
  const facts: [string, ReactNode][] = made
    ? [
        [t("Run"), <Reference key="r" subject={`run:${s.run}`} />],
        [t("Workflow"), <Reference key="w" subject={`workflow:${made.externalParameters.workflow.id}`} plain />],
        [t("Version"), String(made.externalParameters.workflow.version)],
        [t("Step"), <bdi key="s">{made.externalParameters.step}</bdi>],
        ...(code ? [[t("Code"), <Commit key="c" id={code.digest.gitCommit ?? ""} />] as [string, ReactNode]] : []),
        [t("Machine"), <span key="m" className="mono">{last(runDetails?.builder.id ?? "")}</span>],
        [t("Made"), <Time key="t" at={s.made_at} />],
      ]
    : [];
  return (
    <Section
      title={s.name}
      actions={
        <button type="button" className="button" onClick={() => save(`${s.name.split("/").pop()}.intoto.json`, JSON.stringify(s.envelope))}>
          <Download aria-hidden="true" />
          {t("Signed statement")}
        </button>
      }
    >
      {made ? (
        <StatusMark mark="done" tone="good">
          {t("The signature fits this statement")}
        </StatusMark>
      ) : (
        <StatusMark mark="failed" tone="bad">
          {t("The signature does not fit. Do not rely on this statement.")}
        </StatusMark>
      )}
      {made?.internalParameters.untrusted && <Tag tone="wait">{t("Made from untrusted content")}</Tag>}
      {made?.internalParameters.test && <Tag tone="wait">{t("Made in a test")}</Tag>}
      <Facts facts={facts} />
      {made?.externalParameters.command && <pre className="output">{made.externalParameters.command}</pre>}
      {from.some((x) => x.digest.sha256) && (
        <>
          <h3>{t("Made with")}</h3>
          <ul className="made-with small">
            {from
              .filter((x) => x.digest.sha256)
              .map((x) => (
                <li key={`${x.uri} ${x.name}`}>
                  <span className="mono">{x.name ?? x.uri.replace("docker://", "")}</span> <span className="mono muted">{(x.digest.sha256 ?? "").slice(0, 16)}</span>
                </li>
              ))}
          </ul>
          <p className="muted small">{t("Which image it was is what the machine said. The rest Plumbline knows itself.")}</p>
        </>
      )}
    </Section>
  );
}

function PublicKeys() {
  const read = useRead("origin.keys", {});
  return (
    <Section title={t("Check it without Plumbline")}>
      <p className="muted">{t("A statement is an in-toto statement with SLSA provenance, in a DSSE envelope. Tools for those formats check it with this public key.")}</p>
      <Loaded read={read}>
        {(k) => (
          <>
            {k.items.map((x) => (
              <Copyable key={x.id} value={x.pem} label={t("Public key {id}", { id: x.id })} />
            ))}
          </>
        )}
      </Loaded>
    </Section>
  );
}

export function WhereFrom() {
  const [params, setParams] = useSearchParams();
  const hash = params.get("hash") ?? "";
  const [name, setName] = useState("");
  const read = useRead("origin.find", { hash }, hash !== "");
  const look = async (file: File | undefined) => {
    if (!file) return;
    setName(file.name);
    setParams({ hash: await hashOf(file) });
  };
  return (
    <Page title={t("Where a file came from")} crumbs={[{ name: t("Workflows"), to: "/workflows/runs" }]}>
      <div className="origin">
        <p className="muted">{t("Choose a file to see which code, step and image made it. The file is not sent anywhere, only its SHA-256.")}</p>
        <label className="button">
          <FileSearch aria-hidden="true" />
          {t("Choose a file")}
          <input type="file" className="unseen" onChange={(e) => void look(e.target.files?.[0])} />
        </label>
        {hash && (
          <p className="small">
            {name && <bdi>{name} </bdi>}
            <span className="mono muted hash">{hash}</span>
          </p>
        )}
      </div>
      {hash && (
        <Loaded
          read={read}
          empty={(r) =>
            r.items.length === 0 && (
              <Notice title={t("No step here made this file")}>
                <p>{t("Or it was made where you have no access. A file is known if a step kept it and succeeded.")}</p>
              </Notice>
            )
          }
        >
          {(r) => (
            <>
              {r.items.map((s) => (
                <Statement key={`${s.run}/${s.at}/${s.item}/${s.name}`} of={s} />
              ))}
            </>
          )}
        </Loaded>
      )}
      <PublicKeys />
    </Page>
  );
}
