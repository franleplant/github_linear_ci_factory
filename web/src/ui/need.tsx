import { type ReactNode, useId } from "react";

/**
 * Something that only a person can settle, and the actions that settle it, so that it can be
 * answered where it is read. The first action is the main one. Give `first` to the one at the top.
 */
export function Need(p: {
  /** What is needed, in a few words: a question, a finished change. */
  kind: string;
  /** Who needs it and for what, such as a `Who` and a `Reference`. */
  from?: ReactNode;
  /** The question itself, as a person would ask it. */
  title: ReactNode;
  /** What there is to know before answering, and what waits for the answer. */
  children?: ReactNode;
  actions: ReactNode;
  first?: boolean | undefined;
}) {
  const id = useId();
  return (
    <article className="need" data-first={p.first} aria-labelledby={id}>
      <p className="need-from">
        <strong>{p.kind}</strong>
        {p.from}
      </p>
      <h2 id={id} dir="auto">
        {p.title}
      </h2>
      {p.children && <div className="need-why">{p.children}</div>}
      <div className="need-actions">{p.actions}</div>
    </article>
  );
}
