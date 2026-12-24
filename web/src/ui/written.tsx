// What is already written about a question, beside it, so that it can be answered at a glance (NAV-14).
import { useRead } from "../api/client";
import { t } from "../text";
import { Reference } from "./things";

/** It takes no room until something is found, because most questions are new. */
export function Written(p: { question: string }) {
  const { data } = useRead("search.known", { question: p.question });
  if (!data?.passages.length) return null;
  return (
    <section className="told-already" aria-label={t("Already written about it")}>
      <h3 className="small muted">{t("The answer may be here already")}</h3>
      <ul>
        {data.passages.map((w) => (
          <li key={w.about}>
            <Reference subject={w.about} />
            <blockquote dir="auto">{w.text.map((x, i) => (x.found ? <mark key={i}>{x.text}</mark> : <span key={i}>{x.text}</span>))}</blockquote>
          </li>
        ))}
      </ul>
    </section>
  );
}
