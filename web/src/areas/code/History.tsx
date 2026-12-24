import { useInfiniteQuery } from "@tanstack/react-query";
import { Link, useParams } from "react-router";
import { Refused, call } from "../../api/client";
import type { Ops, RepoView } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Loaded, More, Notice } from "../../ui";
import { CommitRows, PathLinks, RepoPage, VersionFinder, useAt } from "./parts";
import * as links from "./links";

type HistoryView = Ops["code.commits"]["output"];

export function History(p: { repo: RepoView }) {
  const { "*": path = "" } = useParams();
  const at = useAt();
  const { repo } = p;
  const input = { repo: repo.id, at: at ?? null, path };
  const pages = useInfiniteQuery<HistoryView, Refused, { items: HistoryView["items"]; gave_up: boolean; moved_from: HistoryView["moved_from"] }, unknown[], string | null>({
    queryKey: ["code.commits", input, "all"],
    queryFn: ({ pageParam }) => call("code.commits", { ...input, after: pageParam }),
    initialPageParam: null,
    getNextPageParam: (last) => last.next ?? undefined,
    select: (d) => ({ items: d.pages.flatMap((x) => x.items), gave_up: d.pages.some((x) => x.gave_up), moved_from: d.pages.at(-1)?.moved_from ?? null }),
    retry: false,
    enabled: !repo.empty,
  });
  return (
    <RepoPage repo={repo} at="commits" version={at}>
      {repo.empty ? (
        <Notice title={t("No commits yet")}>
          <p>{t("They show up here once something is pushed.")}</p>
        </Notice>
      ) : (
        <>
          <div className="where">
            <VersionFinder repo={repo} at={at} to={(x) => links.view("commits", repo.name, path, x)} />
            {path && <PathLinks repo={repo} path={path} at={at} />}
          </div>
          <Loaded read={pages as never as Parameters<typeof Loaded<HistoryView>>[0]["read"]}>
            {(h) => (
              <>
                {h.items.length === 0 && !h.gave_up && <p className="muted">{t("No commit here has a file or folder at this address.")}</p>}
                <CommitRows repo={repo} commits={h.items} label={t("Commits")} />
                <More next={pages.hasNextPage ? "more" : null} busy={pages.isFetchingNextPage} onMore={() => void pages.fetchNextPage()} />
                {h.moved_from && (
                  <p className="small">
                    {rich("Before that it was {path}.", { path: <Link className="mono" to={links.view("commits", repo.name, h.moved_from.path, h.moved_from.at)}>{h.moved_from.path}</Link> })}
                  </p>
                )}
                {h.gave_up && <p className="muted small">{t("Only recent history was searched. Older commits may have changed this too.")}</p>}
              </>
            )}
          </Loaded>
        </>
      )}
    </RepoPage>
  );
}
