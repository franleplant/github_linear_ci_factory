// Taking out everything the organization has, or everything that is one's own, in open formats (ADM-8).
import { Download, PackageOpen, Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Route, Routes, useNavigate, useParams } from "react-router";
import { exportUrl, useRead } from "../../api/client";
import type { Export, ExportOf } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Act, By, CheckField, Facts, FormButton, Loaded, Notice, ObjectPage, Page, Row, Rows, Section, SelectField, Side, TextField, Time } from "../../ui";
import { size } from "../workflows/common";
import { ExportState, named, step } from "./state";
import "./exports.css";

const moving = (e: Pick<Export, "state">): boolean => step(e) === "making";

function NewExport(p: { all: boolean }) {
  const go = useNavigate();
  const [of, setOf] = useState<string>(p.all ? "organization" : "mine");
  const [secret, setSecret] = useState(false);
  const whole = of === "organization";
  const options = [...(p.all ? [{ value: "organization", name: t("All of the organization") }] : []), { value: "mine", name: t("What is my own") }];
  return (
    <FormButton
      op="exports.start"
      primary
      icon={<PackageOpen aria-hidden="true" />}
      label={t("New export")}
      input={(form) => ({
        of: String(form.get("of")) as ExportOf,
        private: whole && form.get("private") != null,
        reason: whole ? String(form.get("reason") ?? "") : "",
      })}
      onDone={(e) => void go(`/exports/${e.id}`)}
    >
      <SelectField name="of" label={t("What")} options={options} defaultValue={of} onChange={setOf} />
      <p className="muted">
        {whole
          ? t("Repositories with their history, tickets, pull requests, evidence, runs, channels and files, as far as you can see them. No secrets.")
          : t("What you wrote, made and uploaded, your settings and drafts, as far as you can still see it.")}
      </p>
      {whole && <CheckField name="private" label={t("With private conversations")} hint={t("Private channels and direct messages that you are not in. Everyone is told now, and it begins a day later.")} onChange={setSecret} />}
      {whole && secret && <TextField name="reason" label={t("Reason")} hint={t("Everyone in the organization reads this.")} maxLength={500} required />}
    </FormButton>
  );
}

function All() {
  const read = useRead("exports.list", {}, true, (r) => r.exports.some(moving));
  return (
    <Page title={t("Exports")} actions={read.data && <NewExport all={read.data.can_export_all} />}>
      <Loaded
        read={read}
        empty={(r) =>
          r.exports.length === 0 && (
            <Notice title={t("Nothing was exported yet")}>
              <p>{t("An export is one archive that other programs can use: repositories that Git can clone, everything else as JSON with a description of each field, and all files.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <Rows label={t("Exports")}>
            {r.exports.map((e) => (
              <Row key={e.id} to={`/exports/${e.id}`} title={named(e)} meta={<><By of={e.by} /> <Time at={e.asked_at} /></>} status={<ExportState of={e} />} />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}

function What(p: { of: Export }) {
  const s = p.of.state;
  if (typeof s === "string") return s === "making" ? <Notice title={t("It is being made")}><p>{t("You can leave this page. You are told when it is ready.")}</p></Notice> : <Notice title={t("It was deleted after a week")} />;
  if ("announced" in s)
    return (
      <Notice title={t("Everyone was told")}>
        <p>
          {t("It has private channels and direct messages, and begins")} <Time at={s.announced.begins_at} />.
        </p>
      </Notice>
    );
  if ("failed" in s) return <Notice title={t("It could not be made")}><p>{t(s.failed.why)}</p></Notice>;
  if ("stopped" in s)
    return (
      <Notice title={t("It was deleted")}>
        <p>
          <By of={s.stopped.by} />
        </p>
      </Notice>
    );
  return null;
}

function One() {
  const { id = "" } = useParams();
  const read = useRead("exports.get", { export: id }, true, moving);
  const me = useRead("access.me", {});
  return (
    <Loaded read={read}>
      {(e) => {
        const state = e.state;
        const until = typeof state === "object" && "ready" in state ? state.ready.until : null;
        const live = until != null || step(e) === "making" || step(e) === "announced";
        const own = me.data?.id === e.by.member;
        const kinds = Object.entries(e.records).filter(([, n]) => (n ?? 0) > 0);
        return (
          <ObjectPage
            subject={`export:${e.id}`}
            title={named(e)}
            crumbs={[{ name: t("Exports"), to: "/exports" }]}
            status={<ExportState of={e} />}
            actions={
              <>
                {until != null && own && (
                  <a className="button primary" href={exportUrl(e.id)} download>
                    <Download aria-hidden="true" /> {t("Download")}
                  </a>
                )}
                {live && (
                  <Act op="exports.delete" input={{ export: e.id }} icon={Trash2} label={until != null ? t("Delete") : t("Stop")} />
                )}
              </>
            }
            side={
              <Side title={t("About it")}>
                <Facts
                  facts={[
                    [t("Asked for by"), <By key="by" of={e.by} />],
                    [t("Asked for"), <Time key="at" at={e.asked_at} />],
                    ...(e.reason ? [[t("Reason"), <span key="why" dir="auto">{e.reason}</span>] as [string, ReactNode]] : []),
                    ...(until != null ? [[t("There until"), <Time key="until" at={until} />] as [string, ReactNode]] : []),
                    ...(e.size > 0 ? [[t("Size"), size(e.size)] as [string, ReactNode]] : []),
                    ...(e.files > 0 ? [[t("Files"), number(e.files)] as [string, ReactNode]] : []),
                    ...(e.missing > 0 ? [[t("Not found"), plural(e.missing, { one: "{n} file", other: "{n} files" })] as [string, ReactNode]] : []),
                  ]}
                />
              </Side>
            }
          >
            <What of={e} />
            {until != null && !own && <p className="muted">{t("Only whoever asked for an export can download it.")}</p>}
            {until != null && own && (
              <p>
                {t("One archive for any program that opens tar files. README.md in it says what is where.")} <a className="link" href="/help/exports">{t("How to use it")}</a>
              </p>
            )}
            {kinds.length > 0 && (
              <Section title={t("What is in it")}>
                <table className="export-kinds">
                  <thead>
                    <tr>
                      <th scope="col">{t("Folder")}</th>
                      <th scope="col">{t("Records")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {kinds.map(([name, n]) => (
                      <tr key={name}>
                        <th scope="row">
                          <code>{name}</code>
                        </th>
                        <td>{number(n ?? 0)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </Section>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}

export function Exports() {
  return (
    <Routes>
      <Route index element={<All />} />
      <Route path=":id" element={<One />} />
    </Routes>
  );
}
