// Everything someone follows, muted or chose not to follow, in one place (NAV-11).
import { Bell, BellOff, BellRing, Folder } from "lucide-react";
import { useState } from "react";
import { useRead } from "../../api/client";
import type { FollowState } from "../../api/ops.gen";
import { t } from "../../text";
import { Loaded, Menu, More, Notice, Row, Rows, followWord, useFollowChoices, useKind } from "../../ui";

function One(p: { state: FollowState }) {
  const { state } = p;
  const [object = "", path] = state.subject.split("#");
  const { kind, id } = useKind(object);
  const choices = useFollowChoices(state);
  const Kind = path ? Folder : (kind?.icon ?? Bell);
  const Icon = state.following === "on" ? BellRing : state.following === "muted" ? BellOff : Bell;
  const word = state.following === "off" ? t("Not following") : followWord(state);
  const to = kind && (path ? `${kind.to(id)}/files/${path.split("/").map(encodeURIComponent).join("/")}` : kind.to(id));
  return (
    <Row
      lead={<Kind aria-label={path ? t("Path in a repository") : kind?.name} />}
      title={state.title ?? state.subject}
      {...(state.title && to ? { to } : {})}
      meta={state.title ? (state.chosen && t("You chose this")) : t("You cannot see this any more")}
      actions={
        <Menu
          label={t("What you hear of {what}", { what: state.title ?? state.subject })}
          className="inline-choice"
          button={
            <>
              <Icon aria-hidden="true" />
              {/* On this page that is said by the bell, and only what is different is worth a word. */}
              {state.following === "on" ? <span className="unseen">{word}</span> : word}
              <bdi className="unseen">{state.title ?? state.subject}</bdi>
            </>
          }
          choices={choices}
        />
      }
    />
  );
}

function PageOf(p: { after: string | null; last: boolean; onMore: (next: string) => void }) {
  const read = useRead("inbox.following", { after: p.after });
  return (
    <Loaded read={read}>
      {(page) => (
        <>
          {page.items.length > 0 ? (
            <Rows label={t("What you follow")} className="followed">
              {page.items.map((s) => (
                <One key={s.subject} state={s} />
              ))}
            </Rows>
          ) : (
            p.after === null && (
              <Notice title={t("You follow nothing yet")}>
                <p>{t("Taking part in something follows it. To follow anything else, press F on its page: a ticket, project, pull request, workflow or repository.")}</p>
              </Notice>
            )
          )}
          {p.last && <More next={page.next} busy={read.isFetching} onMore={() => page.next && p.onMore(page.next)} />}
        </>
      )}
    </Loaded>
  );
}
export function Following() {
  const [pages, setPages] = useState<(string | null)[]>([null]);
  return pages.map((after, i) => <PageOf key={after ?? ""} after={after} last={i === pages.length - 1} onMore={(next) => setPages([...pages, next])} />);
}
