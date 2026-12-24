// The programs that act for people here, and which may (MCP-6).
import { ShieldCheck } from "lucide-react";
import { Route, Routes } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { ConnectedProgram } from "../../api/ops.gen";
import { list, rich, t } from "../../text";
import { Act, CheckField, FormButton, Loaded, Notice, Nowhere, Page, Row, Rows, Section, Tabs, TextField, Time, Who } from "../../ui";
import { Connect } from "./Connect";
import { inWords } from "./access";
import "./programs.css";

function One(p: { connection: ConnectedProgram; places: Map<string, string>; everyone: boolean }) {
  const c = p.connection;
  return (
    <Row
      title={c.name}
      meta={
        <span className="facts-line">
          {p.everyone && <Who id={c.member} />}
          <span>{c.host ?? t("On their own machine")}</span>
          <span>{inWords(c.caps, p.places)}</span>
          <span>{c.last_used ? rich(t("Used {when}"), { when: <Time at={c.last_used} /> }) : t("Not used lately")}</span>
          {c.ends && <span>{rich(t("Ends {when}"), { when: <Time at={c.ends} /> })}</span>}
        </span>
      }
      actions={<Act op="programs.remove" input={{ connection: c.id }} label={t("Disconnect")} />}
    />
  );
}

function Allowed() {
  const rules = useRead("programs.rules", {});
  return (
    <Section
      title={t("Which programs are allowed")}
      actions={
        rules.data && (
          <FormButton
            op="programs.set_rules"
            editing="program_rules:all"
            icon={<ShieldCheck aria-hidden="true" />}
            label={t("Change")}
            submit={t("Save")}
            input={(form) => {
              const hosts = String(form.get("hosts")).split(/[\s,]+/).filter(Boolean);
              return { local: form.get("local") !== null, ...(form.get("any") === null ? { hosts } : {}) };
            }}
          >
            <CheckField name="any" label={t("Programs of any website")} defaultChecked={!rules.data.hosts} />
            <TextField
              name="hosts"
              label={t("Or only those of these websites")}
              hint={t("Such as example.com, which stands for everything under it too. It counts when the box above is empty.")}
              mono
              defaultValue={(rules.data.hosts ?? []).join(" ")}
            />
            <CheckField name="local" label={t("Programs on people's own machines")} hint={t("Nobody can check what these call themselves.")} defaultChecked={rules.data.local} />
            <p className="muted small">{t("Programs that are connected and no longer allowed are disconnected at once.")}</p>
          </FormButton>
        )
      }
    >
      {rules.data && (
        <ul>
          <li>
            {!rules.data.hosts
              ? t("Programs of any website can be connected.")
              : rules.data.hosts.length === 0
                ? t("No program of a website can be connected.")
                : t("Programs of {websites} can be connected.", { websites: list(rules.data.hosts) })}
          </li>
          <li>{rules.data.local ? t("Programs on people's own machines can be connected.") : t("Programs on people's own machines cannot be connected.")}</li>
        </ul>
      )}
    </Section>
  );
}

function All(p: { everyone?: boolean }) {
  const everyone = p.everyone ?? false;
  const read = useAll("programs.list", { everyone });
  const teams = useAll("access.teams", {});
  const places = new Map(teams.data?.items.map((x) => [x.scope, x.name]));
  return (
    <Page
      title={t("Connected programs")}
      tabs={
        <Tabs
          label={t("Whose programs")}
          at={everyone ? "/programs/everyone" : "/programs"}
          tabs={[
            { to: "/programs", name: t("Yours") },
            { to: "/programs/everyone", name: t("Everyone's") },
          ]}
        />
      }
    >
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={t("No program is connected")}>
              <p>{t("Give an agent or another program the address of this organization, and it brings you here to decide what it may do.")}</p>
              <p>
                <a href="/help/guide/connect">{t("How to connect an agent")}</a>
              </p>
            </Notice>
          )
        }
      >
        {(r) => (
          <Rows label={t("Connected programs")}>
            {r.items.map((c) => (
              <One key={c.id} connection={c} places={places} everyone={everyone} />
            ))}
          </Rows>
        )}
      </Loaded>
      {everyone && <Allowed />}
    </Page>
  );
}

export function Programs() {
  return (
    <Routes>
      <Route index element={<All />} />
      <Route path="everyone" element={<All everyone />} />
      <Route path="new" element={<Connect />} />
      <Route path="*" element={<Nowhere />} />
    </Routes>
  );
}
