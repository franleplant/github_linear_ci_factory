// What to enter at another service, such as a cloud, so that it lets this workflow in without a key (CI-21).
import { Copy, KeyRound } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { CodeSnippet, Copyable, Dialog, Loaded, Notice, type Option, SelectField, Side, toast } from "../../ui";
import { PlainLink } from "./common";

type Proofs = Ops["workflows.proofs"]["output"];
type Case = Proofs["cases"][number];

/** What a run is for, in words. */
function named(c: Case): string {
  const name = c.name ?? "";
  const all: Record<string, string> = {
    target: t("Deployments to {name}", { name }),
    branch: t("Runs for {name}", { name }),
    pull_request: t("Runs for a pull request"),
    merge_queue: t("Runs for the merge queue"),
    schedule: t("Runs by schedule"),
    by_hand: t("Runs started by hand"),
    request: t("Runs that another service asks for"),
    event: t("Runs for another event"),
    test: t("Tests of the workflow"),
  };
  return all[c.for] ?? c.for;
}
/** Why letting this in is more than it seems. */
const careful: Record<string, string> = {
  pull_request: t("Whoever can open a pull request from a branch here decides what such a run does, before anyone has looked at it."),
  merge_queue: t("Such a run tests changes that may never land."),
  test: t("Whoever can test the workflow decides what is in it at that moment."),
};

type Told = { issuer: string; service: string; subject: string };
/** What the large clouds call these values, and how to enter them there. */
function steps({ issuer, service, subject }: Told): { name: string; text: string; language: string }[] | undefined {
  const at = issuer.replace(/^https?:\/\//, "");
  if (service === "sts.amazonaws.com") {
    const only = { [`${at}:aud`]: service, [`${at}:sub`]: subject };
    const allow = { Effect: "Allow", Principal: { Federated: `arn:aws:iam::ACCOUNT:oidc-provider/${at}` }, Action: "sts:AssumeRoleWithWebIdentity", Condition: { StringEquals: only } };
    return [
      { name: t("Once for each AWS account, say who vouches"), language: "sh", text: `aws iam create-open-id-connect-provider \\\n  --url ${issuer} \\\n  --client-id-list ${service}` },
      { name: t("As the trust policy of the role that the workflow should have"), language: "json", text: JSON.stringify({ Version: "2012-10-17", Statement: [allow] }, null, 2) },
      { name: t("In the step"), language: "toml", text: `prove = { AWS_WEB_IDENTITY_TOKEN_FILE = "${service}" }\nenv = { AWS_ROLE_ARN = "arn:aws:iam::ACCOUNT:role/ROLE" }` },
    ];
  }
  const google = /\/\/iam\.googleapis\.com\/(projects\/[^/]+\/locations\/global\/workloadIdentityPools\/([^/]+))\/providers\/([^/]+)$/.exec(service);
  if (google) {
    const [, pool = "", name = "", provider = ""] = google;
    return [
      {
        name: t("Once for each project, say who vouches"),
        language: "sh",
        text: `gcloud iam workload-identity-pools create ${name} --location=global\ngcloud iam workload-identity-pools providers create-oidc ${provider} \\\n  --location=global --workload-identity-pool=${name} \\\n  --issuer-uri=${issuer} \\\n  --attribute-mapping=google.subject=assertion.sub`,
      },
      { name: t("Whom to give a role, such as one for a bucket"), language: "sh", text: `gcloud storage buckets add-iam-policy-binding gs://BUCKET \\\n  --role=roles/storage.objectAdmin \\\n  --member=principal://iam.googleapis.com/${pool}/subject/${subject}` },
      {
        name: t("A file for the repository. It says where the proof is, and nothing secret"),
        language: "sh",
        text: `gcloud iam workload-identity-pools create-cred-config \\\n  ${pool}/providers/${provider} \\\n  --credential-source-file=/.step/proofs/GOOGLE_PROOF \\\n  --output-file=google.json`,
      },
      { name: t("In the step"), language: "toml", text: `prove = { GOOGLE_PROOF = "${service}" }\nenv = { GOOGLE_APPLICATION_CREDENTIALS = "google.json" }` },
    ];
  }
  if (service === "api://AzureADTokenExchange")
    return [
      { name: t("As the file credential.json"), language: "json", text: JSON.stringify({ name: "plumbline", issuer, subject, audiences: [service] }, null, 2) },
      { name: t("Add it to the application that the workflow should act as"), language: "sh", text: "az ad app federated-credential create --id APPLICATION --parameters credential.json" },
      { name: t("In the step"), language: "toml", text: `prove = { AZURE_FEDERATED_TOKEN_FILE = "${service}" }\nenv = { AZURE_CLIENT_ID = "APPLICATION", AZURE_TENANT_ID = "TENANT" }` },
    ];
  return undefined;
}

function Told(p: { proofs: Proofs }) {
  const { issuer, services, cases, minutes } = p.proofs;
  const [service, setService] = useState(services[0] ?? "");
  const [chosen, setChosen] = useState("0");
  const one = cases[Number(chosen)];
  if (!issuer)
    return (
      <Notice title={t("Save the workflow once more")}>
        <p>{t("It is older than this way of signing in. Once it is saved, everything here has a value.")}</p>
      </Notice>
    );
  if (!one) return null;
  const shown = one.subject ? steps({ issuer, service, subject: one.subject }) : [];
  const which: Option[] = cases.map((c, i) => ({ value: String(i), name: named(c) }));
  return (
    <div className="workflows-trust">
      <p>{t("Nobody has to store a key for it. Plumbline vouches for each run, and what it gives the run ends after {minutes} minutes.", { minutes })}</p>
      {!issuer.startsWith("https://") && (
        <p className="notice boxed" role="status">
          {t("Services on the internet cannot reach the address of this Plumbline, so they cannot check what it says. It needs one that begins with https.")}
        </p>
      )}
      {services.length > 1 && <SelectField name="service" label={t("Service")} options={services.map((s) => ({ value: s, name: s }))} onChange={setService} />}
      <SelectField name="case" label={t("Whom it should let in")} hint={t("Choose only what needs it. For more than one, enter each by itself.")} options={which} onChange={setChosen} />
      {careful[one.for] && <p className="muted">{careful[one.for]}</p>}
      {!one.subject ? (
        <p className="notice boxed">{t("There is no such branch yet, or no change came to it for long. It has a subject once one does.")}</p>
      ) : (
        <>
          {shown?.map((s) => (
            <section key={s.name}>
              <header>
                <h3>{s.name}</h3>
                <button type="button" className="button" onClick={() => void navigator.clipboard.writeText(s.text).then(() => toast({ text: t("Copied") }))}>
                  <Copy aria-hidden="true" />
                  {t("Copy")}
                  <span className="unseen">{s.name}</span>
                </button>
              </header>
              <CodeSnippet language={s.language} text={s.text} />
            </section>
          ))}
          <details open={!shown} className="workflows-values">
            <summary>{t("The values by themselves")}</summary>
            <Copyable label={t("Issuer")} value={issuer} hint={t("Who vouches. Some call it the provider.")} />
            <Copyable label={t("Audience")} value={service} hint={t("Whom it is for. Nobody else accepts it.")} />
            <Copyable label={t("Subject")} value={one.subject} hint={t("Compare it in full. It is never given to anything else, also not to a new branch or workflow with the same name.")} />
          </details>
        </>
      )}
      <p>
        <PlainLink to="/help/guide/clouds">{t("Step by step, for each cloud")}</PlainLink>
      </p>
    </div>
  );
}

/** At the side of a workflow that proves to other services who it is. */
export function Trust(p: { workflow: string; services: string[] }): ReactNode {
  const [open, setOpen] = useState(false);
  const read = useRead("workflows.proofs", { workflow: p.workflow }, open);
  const names = p.services.join(", ");
  return (
    <Side title={t("Signs in without a key")}>
      <p>{rich("To {services}", { services: <bdi className="mono">{names}</bdi> })}</p>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        <KeyRound aria-hidden="true" />
        {t("Let it in there")}
      </button>
      <Dialog open={open} wide label={t("Let this workflow in without a key")} onClose={() => setOpen(false)}>
        <Loaded read={read}>{(proofs) => <Told proofs={proofs} />}</Loaded>
      </Dialog>
    </Side>
  );
}
