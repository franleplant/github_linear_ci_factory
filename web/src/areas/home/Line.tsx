// One thing in a list on Now, with what it is, one sentence about it, and since when.
import { CircleHelp } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { fromServer } from "../../text";
import { Time, useKind } from "../../ui";

function Title(p: { about: string; title: string | null | undefined }) {
  const { kind, id } = useKind(p.about);
  const title = (
    <span className="name" dir="auto">
      {p.title ?? id}
    </span>
  );
  return kind ? (
    <Link className="row-main" to={kind.to(id)}>
      {title}
    </Link>
  ) : (
    <span className="row-main">{title}</span>
  );
}
export function Line(p: { about: string; title: string | null | undefined; what: string; more?: ReactNode; end?: ReactNode; since?: number }) {
  const { kind } = useKind(p.about);
  const Icon = kind?.icon ?? CircleHelp;
  return (
    <li className="row home-row">
      <Icon aria-label={kind?.name} className="home-kind" />
      <Title about={p.about} title={p.title} />
      <span className="meta home-age">{p.since !== undefined && <Time at={p.since} style="age" />}</span>
      <span className="home-what">
        {p.end}
        {p.what && <span dir="auto">{fromServer(p.what)}</span>}
        {p.more}
      </span>
    </li>
  );
}
