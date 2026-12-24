// How much an agent or a workflow asks of people, for whoever answers for it (NAV-14).
import type { ReactNode } from "react";
import { Link } from "react-router";
import { useRead } from "../api/client";
import { duration, number, plural, t } from "../text";
import { Facts, Side } from "./page";

/** `by` is who asked, such as `member:k3f9` or `workflow:k3f9`. Shows nothing if it never asked. */
export function Questions(p: { by: string }) {
  const q = useRead("decisions.questions", { by: p.by }).data;
  if (!q || q.asked === 0) return null;
  const facts: [string, ReactNode][] = [
    [
      t("Asked"),
      <Link key="all" to={`/chat/decisions?view=closed&by=${p.by}`}>
        {q.more ? t("more than {n} times", { n: number(q.asked) }) : plural(q.asked, { one: "{n} time", other: "{n} times" })}
      </Link>,
    ],
  ];
  const some = (name: string, n: number) => n > 0 && facts.push([name, number(n)]);
  some(t("Answered"), q.answered);
  some(t("Settled in advance"), q.settled);
  some(t("Nobody answered in time"), q.expired);
  some(t("Withdrawn"), q.withdrawn);
  some(t("Still waiting"), q.open);
  if (q.waited != null) facts.push([t("Half waited at most"), duration(q.waited)]);
  if (q.longest != null && q.answered > 1) facts.push([t("Longest wait"), duration(q.longest)]);
  if (q.recommended > 0) facts.push([t("Answered as it recommended"), t("{n} of {all}", { n: number(q.followed), all: number(q.recommended) })]);
  return (
    <Side title={t("Its questions in 12 weeks")}>
      <Facts facts={facts} />
      {q.recommended >= 10 && q.followed === q.recommended && <p className="small muted">{t("Every answer was the one it recommended. It may not need to ask.")}</p>}
    </Side>
  );
}
