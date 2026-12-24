// Keeping something for later, with a note and a reminder (NAV-16).
import { Bookmark, BookmarkCheck } from "lucide-react";
import { useState } from "react";
import { useRead } from "../api/client";
import type { RemindWhen, SavedThing } from "../api/ops.gen";
import { dayAt, t } from "../text";
import { Act } from "./act";
import { Dialog } from "./dialog";
import { Form, SelectField, TextField } from "./form";
import { useCommand } from "./commands";

const at = (days: number, hour: number): number => {
  const d = new Date();
  d.setDate(d.getDate() + days);
  d.setHours(hour, 0, 0, 0);
  return d.getTime();
};
/** The choices people mean most often. Another time has a field of its own. */
function remindIn(choice: string, other: string): { remind_at?: number; remind_when?: RemindWhen } {
  if (choice === "changes" || choice === "over") return { remind_when: choice };
  if (choice === "hour") return { remind_at: Date.now() + 3_600_000 };
  if (choice === "tomorrow") return { remind_at: at(1, 9) };
  if (choice === "week") return { remind_at: at(7, 9) };
  if (choice === "other") return { remind_at: new Date(other).getTime() };
  return {};
}
const inField = (ms: number) => {
  const d = new Date(ms);
  return `${dayAt(ms)}T${[d.getHours(), d.getMinutes()].map((n) => String(n).padStart(2, "0")).join(":")}`;
};

export function SaveDialog(p: { subject: string; saved?: SavedThing | undefined; open: boolean; onClose: () => void }) {
  return (
    <Dialog open={p.open} label={t("Save for later")} onClose={p.onClose}>
      <SaveForm subject={p.subject} saved={p.saved} onClose={p.onClose} />
    </Dialog>
  );
}
function SaveForm(p: { subject: string; saved?: SavedThing | undefined; onClose: () => void }) {
  const { saved } = p;
  const now = saved?.remind_at ? "other" : (saved?.remind_when ?? "");
  const [when, setWhen] = useState<string>(now);
  return (
    <Form
      op="inbox.save"
      submit={t("Save")}
      onCancel={p.onClose}
      onDone={p.onClose}
      input={(f) => ({ about: p.subject, note: String(f.get("note")), ...remindIn(String(f.get("when")), String(f.get("other"))) })}
    >
      <TextField name="note" label={t("Note")} hint={t("Only you see it.")} rows={2} maxLength={1000} autoFocus defaultValue={saved?.note ?? ""} />
      <SelectField
        name="when"
        label={t("Remind me")}
        defaultValue={now}
        onChange={setWhen}
        options={[
          { value: "", name: t("Not at all") },
          { value: "hour", name: t("In an hour") },
          { value: "tomorrow", name: t("Tomorrow morning") },
          { value: "week", name: t("In a week") },
          { value: "other", name: t("At another time") },
          { value: "changes", name: t("When anything happens to it") },
          { value: "over", name: t("When it is over, such as merged or done") },
        ]}
      />
      {when === "other" && <TextField name="other" type="datetime-local" label={t("Time")} required defaultValue={inField(saved?.remind_at ?? at(1, 9))} />}
    </Form>
  );
}

/** Whether what is on the page is saved, and a way to do it. */
export function Save(p: { subject: string }) {
  // The first page has all there is about one object.
  const { data } = useRead("inbox.saved", { about: p.subject });
  const [open, setOpen] = useState(false);
  const saved = data?.items[0];
  useCommand(data ? { id: "save", name: t("Save for later"), request: { op: "inbox.save", input: { about: p.subject } }, run: () => setOpen(true) } : null);
  if (!data) return null;
  const Icon = saved ? BookmarkCheck : Bookmark;
  return (
    <>
      <button type="button" className="inline-choice" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        <Icon aria-hidden="true" />
        {saved ? t("Saved") : t("Save for later")}
      </button>
      <SaveDialog subject={p.subject} saved={saved} open={open} onClose={() => setOpen(false)} />
    </>
  );
}
export const Unsave = (p: { about: string; name: string }) => <Act op="inbox.unsave" input={{ about: p.about }} of={p.name} compact icon={BookmarkCheck} />;
