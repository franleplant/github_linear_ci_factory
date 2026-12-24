// What people do about content that should not be there: report it, hide it, lock what follows it,
// and block whoever wrote it (ADM-13).
import { Ban, EyeOff, Flag, Lock } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useRead } from "../../api/client";
import type { Hidden, HiddenAs } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, type Choice, Dialog, Form, FormButton, SelectField, Side, TextField, Time, Who, toast, useMembers } from "../../ui";

export const whys: Record<HiddenAs, string> = {
  spam: t("Spam"),
  abuse: t("Insults or harassment"),
  private: t("Private information of someone"),
  off_topic: t("Nothing to do with the subject"),
  outdated: t("Out of date"),
  other: t("Something else"),
};
const reasons = Object.entries(whys).map(([value, name]) => ({ value, name }));
const forDays = [
  { value: "1", name: t("For a day") },
  { value: "7", name: t("For a week") },
  { value: "30", name: t("For 30 days") },
  { value: "", name: t("Until someone lifts it") },
];
const why = (form: FormData) => String(form.get("why")) as HiddenAs;

/** The fields to block someone, for a form of their own or a dialog. */
export function BlockFields() {
  return (
    <>
      <p className="muted">{t("They can still read what is public here. They cannot write, open anything or push, and neither can their agents.")}</p>
      <SelectField name="days" label={t("For how long")} options={forDays} defaultValue="7" />
      <TextField name="reason" label={t("Why")} hint={t("Only those who manage this place read it.")} rows={2} required maxLength={2000} />
    </>
  );
}
export const blocking = (form: FormData, place: string | null, whom: string) => ({
  place,
  whom,
  days: form.get("days") ? Number(form.get("days")) : null,
  reason: String(form.get("reason")),
});

type On = { on: string; by: string; mine: boolean; manages: boolean; hidden: boolean; place?: string };

/** What can be done about a message, for its menu, and the dialogs that this opens. */
export function useModeration(p: On): { choices: Choice[]; dialogs: ReactNode } {
  const [doing, setDoing] = useState<"report" | "hide" | "block" | "show" | null>(null);
  const close = () => setDoing(null);
  const choices: Choice[] = [
    ...(p.mine || p.manages ? [] : [{ name: t("Report"), run: () => setDoing("report") }]),
    ...(p.manages && !p.hidden ? [{ name: t("Hide"), run: () => setDoing("hide") }] : []),
    ...(p.manages && p.hidden ? [{ name: t("Show again"), run: () => setDoing("show") }] : []),
    ...(p.manages && p.by && !p.mine ? [{ name: t("Block whoever wrote it"), run: () => setDoing("block") }] : []),
  ];
  const dialogs = (
    <>
      <Dialog open={doing === "report"} label={t("Report")} onClose={close}>
        <ReportForm on={p.on} onClose={close} />
      </Dialog>
      <Dialog open={doing === "hide"} label={t("Hide")} onClose={close}>
        <Form op="moderation.hide" input={(f) => ({ on: p.on, why: why(f) })} submit={t("Hide")} onCancel={close} onDone={close}>
          <SelectField name="why" label={t("What it is")} options={reasons} />
          <p className="muted small">{t("Whoever wrote it and those who manage this place can still read it.")}</p>
        </Form>
      </Dialog>
      <Dialog open={doing === "show"} label={t("Show again")} onClose={close}>
        <Form op="moderation.show" input={() => ({ on: p.on })} submit={t("Show again")} onCancel={close} onDone={close}>
          <p>{t("Everyone who can see this place reads it again.")}</p>
        </Form>
      </Dialog>
      <Dialog open={doing === "block"} label={t("Block whoever wrote it")} onClose={close}>
        <Form op="moderation.block" input={(f) => blocking(f, p.place ?? null, p.by)} submit={t("Block")} onCancel={close} onDone={() => (close(), toast({ text: t("Blocked") }))}>
          <BlockFields />
        </Form>
      </Dialog>
    </>
  );
  return { choices, dialogs };
}
function ReportForm(p: { on: string; onClose: () => void }) {
  return (
    <Form
      op="moderation.report"
      input={(f) => ({ on: p.on, why: why(f), text: String(f.get("text") ?? "") })}
      submit={t("Report")}
      onCancel={p.onClose}
      onDone={() => {
        p.onClose();
        toast({ text: t("Those who manage this place look at it.") });
      }}
    >
      <ReportFields />
    </Form>
  );
}
function ReportFields() {
  return (
    <>
      <SelectField name="why" label={t("What is wrong")} options={reasons} />
      <TextField name="text" label={t("Anything they should know")} rows={3} maxLength={2000} />
      <p className="muted small">{t("Those who manage this place see that it was you. Whoever wrote it is not told.")}</p>
    </>
  );
}

/** Says that something was hidden, in place of its words or above them. */
export function HiddenNote(p: { hidden: Hidden }) {
  return (
    <p className="muted chat-gone">
      <EyeOff aria-hidden="true" /> {t("Hidden by someone who manages this place: {why}.", { why: whys[p.hidden.why] })}
    </p>
  );
}

type Over = { on: string; by: string; mine: boolean; hidden: Hidden | null | undefined };

/**
 * What holds for a ticket or a pull request by order of those who manage its place, if anything does. It is
 * in plain view, because it says why someone cannot take part.
 */
export function Order(p: Over) {
  const now = useRead("moderation.get", { on: p.on }).data;
  if (!now || !(p.hidden || now.locked || now.limited)) return null;
  const { yours, locked, limited } = now;
  return (
    <div className="stacked">
      {p.hidden && <HiddenNote hidden={p.hidden} />}
      {locked && (
        <p className="muted">
          <Lock aria-hidden="true" /> {t("Locked. Only those who can write here go on with it.")} {yours && <span dir="auto">{locked.reason}</span>}
        </p>
      )}
      {limited && (
        <p className="muted">
          {limited.only_members ? t("Only members take part here until") : t("Only those who are invited take part here until")} <Time at={limited.until} />
        </p>
      )}
    </div>
  );
}

/** What can be done about it, for the list of rare actions on its page. */
export function Moderate(p: Over) {
  const now = useRead("moderation.get", { on: p.on }).data;
  const members = useMembers();
  if (!now) return null;
  const { yours, locked } = now;
  // An agent is stopped, or put right, on its own page.
  const isAgent = members.get(p.by ?? "")?.kind === "agent";
  return (
    <>
      {!yours && !p.mine && (
        <FormButton op="moderation.report" icon={<Flag aria-hidden="true" />} label={t("Report")} input={(f) => ({ on: p.on, why: why(f), text: String(f.get("text") ?? "") })} onDone={() => toast({ text: t("Those who manage this place look at it.") })}>
          <ReportFields />
        </FormButton>
      )}
      {yours && !locked && (
        <FormButton op="moderation.lock" icon={<Lock aria-hidden="true" />} input={(f) => ({ on: p.on, reason: String(f.get("reason")) })}>
          <TextField name="reason" label={t("Why")} hint={t("Only those who manage this place read it.")} rows={2} required maxLength={2000} />
        </FormButton>
      )}
      {yours && locked && <Act op="moderation.unlock" input={{ on: p.on }} />}
      {yours && !p.hidden && (
        <FormButton op="moderation.hide" icon={<EyeOff aria-hidden="true" />} label={t("Hide what it says")} input={(f) => ({ on: p.on, why: why(f) })}>
          <SelectField name="why" label={t("What it is")} options={reasons} />
        </FormButton>
      )}
      {yours && p.hidden && <Act op="moderation.show" input={{ on: p.on }} />}
      {yours && p.by && !p.mine && !isAgent && (
        <FormButton op="moderation.block" icon={<Ban aria-hidden="true" />} label={t("Block whoever opened it")} input={(f) => blocking(f, null, p.by)} onDone={() => toast({ text: t("Blocked") })}>
          <p>
            <Who id={p.by} />
          </p>
          <BlockFields />
        </FormButton>
      )}
    </>
  );
}

/** The same beside a page that has nothing else to do seldom. Nobody can report what they wrote. */
export function ModerateAside(p: Over) {
  const now = useRead("moderation.get", { on: p.on }).data;
  if (!now || (p.mine && !now.yours)) return null;
  return (
    <Side title={t("More")}>
      <div className="stacked more-of">
        <Moderate {...p} />
      </div>
    </Side>
  );
}
