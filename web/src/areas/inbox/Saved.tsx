// What someone keeps for later, with their notes and reminders (NAV-16).
import { AlarmClock, Bookmark, CircleHelp } from "lucide-react";
import { useState } from "react";
import { useRead } from "../../api/client";
import type { SavedThing } from "../../api/ops.gen";
import { moment, t } from "../../text";
import { Loaded, More, Notice, Row, Rows, SaveDialog, Unsave, useKind } from "../../ui";

const when = (at: number) => moment(at, { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
function One(p: { saved: SavedThing }) {
  const { saved } = p;
  const { kind, id } = useKind(saved.about);
  const [open, setOpen] = useState(false);
  const Icon = kind?.icon ?? CircleHelp;
  const name = saved.title ?? t("Something that is gone, or that you can no longer read");
  const next = saved.remind_at
    ? t("Reminds you on {time}", { time: when(saved.remind_at) })
    : saved.remind_when === "changes"
      ? t("Reminds you when anything happens to it")
      : saved.remind_when === "over"
        ? t("Reminds you when it is over")
        : saved.reminded
          ? t("Reminded you on {time}", { time: when(saved.reminded) })
          : "";
  return (
    <Row
      lead={<Icon aria-label={kind?.name} />}
      title={name}
      {...(saved.title && kind ? { to: kind.to(id) } : {})}
      meta={
        <>
          {saved.note && <bdi>{saved.note}</bdi>}
          {saved.note && next && " · "}
          {next && <span className="muted">{next}</span>}
        </>
      }
      actions={
        <>
          {saved.title && (
            <button type="button" className="icon-button" aria-haspopup="dialog" title={t("Note and reminder")} onClick={() => setOpen(true)}>
              <AlarmClock aria-hidden="true" />
              <span className="unseen">{t("Note and reminder: {what}", { what: name })}</span>
            </button>
          )}
          <Unsave about={saved.about} name={name} />
          <SaveDialog subject={saved.about} saved={saved} open={open} onClose={() => setOpen(false)} />
        </>
      }
    />
  );
}

function PageOf(p: { after: string | null; last: boolean; onMore: (next: string) => void }) {
  const read = useRead("inbox.saved", { after: p.after });
  return (
    <Loaded read={read}>
      {(page) => (
        <>
          {page.items.length > 0 ? (
            <Rows label={t("What you saved")}>
              {page.items.map((s) => (
                <One key={s.about} saved={s} />
              ))}
            </Rows>
          ) : (
            p.after === null && (
              <Notice title={t("You saved nothing yet")} icon={Bookmark}>
                <p>{t("Choose Save on the page of anything, or in the menu of a message. You can add a note, and be reminded at a time or when something happens to it.")}</p>
              </Notice>
            )
          )}
          {p.last && <More next={page.next} busy={read.isFetching} onMore={() => page.next && p.onMore(page.next)} />}
        </>
      )}
    </Loaded>
  );
}
export function Saved() {
  const [pages, setPages] = useState<(string | null)[]>([null]);
  return pages.map((after, i) => <PageOf key={after ?? ""} after={after} last={i === pages.length - 1} onMore={(next) => setPages([...pages, next])} />);
}
