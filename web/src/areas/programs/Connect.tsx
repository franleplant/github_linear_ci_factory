// Where a person decides whether a program may act for them (MCP-6). The program sends them here.
import { Plug } from "lucide-react";
import { useEffect, useState } from "react";
import { useSearchParams } from "react-router";
import { type Secret, issuer, org, secret, useAct, useRead } from "../../api/client";
import type { ProgramView } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Form, Loaded, Notice, Page, RefusalText, SelectField } from "../../ui";
import { EVERYWHERE, type Level, levels, limits } from "./access";

const DAY = 86_400_000;

function About(p: { program: ProgramView }) {
  const { name, host } = p.program;
  return (
    <div className="asker">
      <Plug aria-hidden="true" />
      <div>
        <p className="asks">{rich(t("{program} asks to act for you in {organization}."), { program: <strong><bdi>{name}</bdi></strong>, organization: <strong><bdi>{org()}</bdi></strong> })}</p>
        <p className="muted">
          {host
            ? rich(t("It belongs to {host}."), { host: <strong>{host}</strong> })
            : t("It runs on your own machine, so nobody can check what it calls itself. Go on only if you have just started connecting it yourself.")}
        </p>
      </div>
    </div>
  );
}

export function Connect() {
  const [asked] = useSearchParams();
  const get = (name: string) => asked.get(name) ?? "";
  const scope = asked.get("scope");
  const asking = {
    client_id: get("client_id"),
    redirect_uri: get("redirect_uri"),
    code_challenge: get("code_challenge"),
    code_challenge_method: get("code_challenge_method"),
    ...(scope === null ? {} : { scope }),
  };
  const review = useRead("programs.review", asking, true, (r) => r.looking);
  const teams = useRead("access.teams", {});
  const lookUp = useAct("programs.look_up");
  const unknown = Boolean(review.data && !review.data.program && !review.data.looking && !review.data.problem);
  const { mutate, isIdle } = lookUp;
  useEffect(() => {
    if (unknown && isIdle) mutate({ program: asking.client_id });
  }, [unknown, isIdle, mutate, asking.client_id]);
  // The program gets the code itself. Plumbline is told only its hash.
  const [code, setCode] = useState<Secret>();
  useEffect(() => void secret().then(setCode), []);
  const [left, setLeft] = useState(false);

  const answer = async (values: Record<string, string>) => {
    const to = new URL(asking.redirect_uri);
    const all = { ...values, ...(asked.has("state") ? { state: get("state") } : {}), iss: await issuer() };
    for (const [name, value] of Object.entries(all)) to.searchParams.set(name, value);
    setLeft(true);
    location.assign(to);
  };

  if (left)
    return (
      <Page title={t("Connect a program")}>
        <Notice title={t("Back to the program")}>
          <p>{t("Your answer is on its way. If nothing else opens, you can close this page.")}</p>
        </Notice>
      </Page>
    );
  return (
    <Page title={t("Connect a program")}>
      <Loaded read={review}>
        {(r) => {
          if (r.problem)
            return (
              <Notice title={t("This program cannot be connected")}>
                <p>{t(r.problem)}</p>
              </Notice>
            );
          if (!r.program || !code)
            return (
              <>
                <p role="status">{t("Finding out whose program this is.")}</p>
                <RefusalText error={lookUp.error} />
              </>
            );
          return (
            <div className="connect">
              <About program={r.program} />
              <Form
                op="programs.approve"
                submit={t("Allow")}
                input={(form) => {
                  const days = Number(form.get("days"));
                  return {
                    ...asking,
                    code_hash: code.hash,
                    caps: limits(String(form.get("level")) as Level, String(form.get("place"))),
                    ...(days > 0 ? { expires: Date.now() + days * DAY } : {}),
                  };
                }}
                onDone={() => void answer({ code: code.text })}
                cancel={t("Do not allow")}
                onCancel={() => void answer({ error: "access_denied" })}
              >
                <SelectField name="level" label={t("What it can do")} hint={t("It can never do more than you can.")} options={levels} defaultValue={r.access} />
                <SelectField
                  name="place"
                  label={t("Where")}
                  options={[{ value: EVERYWHERE, name: t("Everywhere you have access") }, ...(teams.data?.items.map((x) => ({ value: x.scope, name: x.name })) ?? [])]}
                />
                <SelectField
                  name="days"
                  label={t("For how long")}
                  options={[
                    { value: "0", name: t("Until you disconnect it") },
                    { value: "1", name: t("One day") },
                    { value: "7", name: t("One week") },
                    { value: "30", name: t("30 days") },
                  ]}
                />
                <p className="muted small">{t("What it does is shown as done by this program for you. You can disconnect it at any time under Connected programs.")}</p>
              </Form>
            </div>
          );
        }}
      </Loaded>
    </Page>
  );
}
