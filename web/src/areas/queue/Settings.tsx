import { t } from "../../text";
import { Facts, Form, TextField, toast } from "../../ui";
import type { QueueNow } from "./state";

type Field = { name: "most" | "least" | "wait_minutes" | "at_once" | "retries" | "overtakes" | "failures" | "test_minutes" | "agent_hours"; label: string; hint: string };
const fields: Field[] = [
  { name: "most", label: t("Largest group"), hint: t("How many entries are tested and merged together. More is cheaper, and a failure takes longer to pin down.") },
  { name: "least", label: t("Smallest group"), hint: t("Wait until this many can be tested together.") },
  { name: "wait_minutes", label: t("Longest wait for others, in minutes"), hint: t("After that, a smaller group is tested.") },
  { name: "at_once", label: t("Tests at the same time"), hint: t("Each expects those ahead of it to pass. If one does not, those behind it start again.") },
  { name: "retries", label: t("Further tries of a failed check"), hint: t("A check that then passes on the same contents is shown as unreliable.") },
  { name: "overtakes", label: t("Times one can be overtaken"), hint: t("After that only an urgent fix goes ahead of it.") },
  { name: "failures", label: t("Failed times with the same contents"), hint: t("After that a pull request has to change before it can be queued again. 0 for no limit, except for those that merge with no person involved.") },
  { name: "test_minutes", label: t("Longest test, in minutes"), hint: t("One that takes longer has failed.") },
  { name: "agent_hours", label: t("Longest pause by an agent, in hours"), hint: t("Then the queue goes on by itself. A freeze counts as a pause here. 0 if agents cannot set one.") },
];

export function Settings(p: { queue: QueueNow }) {
  const { repo, branch, access, version } = p.queue;
  const settings: Partial<Record<Field["name"], number | null>> = p.queue.settings;
  if (access !== "manage")
    return (
      <section className="queue-settings">
        <Facts facts={fields.map((f) => [f.label, settings[f.name] ?? t("No limit")])} />
        <p className="muted small">{t("Someone who manages the repository can change these.")}</p>
      </section>
    );
  return (
    <section className="queue-settings">
      <Form
        op="queue.set"
        key={version}
        editing={{ subject: `queue:${repo}/${branch}`, version }}
        input={(form) => ({ repo, branch, ...Object.fromEntries(fields.map((f) => [f.name, Number(form.get(f.name))])), reason: String(form.get("reason")) })}
        submit={t("Save settings")}
        onDone={() => toast({ text: t("Settings saved") })}
      >
        {fields.map((f) => (
          <TextField key={f.name} name={f.name} type="number" label={f.label} hint={f.hint} defaultValue={String(settings[f.name] ?? 0)} required />
        ))}
        <TextField name="reason" label={t("Why")} hint={t("Whoever this affects reads it, so that they can tell what it is for.")} rows={2} required />
      </Form>
      {p.queue.checks.length === 0 && <p className="muted small">{t("The branch's rules ask for no checks, so everything in line passes at once. Add checks to the rules.")}</p>}
    </section>
  );
}
