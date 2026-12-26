// Says while a ticket is being written that there is one like it, so that nobody asks for the same twice.
import { type ReactNode, type RefObject, useEffect, useRef, useState } from "react";
import { useRead } from "../../api/client";
import { t } from "../../text";
import { Reference } from "../../ui";

/** What the title of the form around it says, once whoever writes it pauses. */
function useTitle() {
  const at = useRef<HTMLDivElement>(null);
  const [title, setTitle] = useState("");
  useEffect(() => {
    const form = at.current?.closest("form");
    if (!form) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const look = () => {
      clearTimeout(timer);
      timer = setTimeout(() => setTitle(form.querySelector<HTMLInputElement>("input[name=title]")?.value.trim() ?? ""), 300);
    };
    // It may have been filled in before anyone typed here.
    look();
    form.addEventListener("input", look);
    return () => {
      clearTimeout(timer);
      form.removeEventListener("input", look);
    };
  }, []);
  return { at, title };
}

/** What there is now, but nothing new while a list in this form is open: it would push the list away under the finger. */
function useBetweenChoices<T>(now: T, at: RefObject<HTMLElement | null>): T {
  const [shown, setShown] = useState(now);
  useEffect(() => {
    const form = at.current?.closest("form");
    const show = () => {
      if (!form?.querySelector('[role="combobox"][aria-expanded="true"]')) setShown(now);
    };
    show();
    if (!form) return;
    const watch = new MutationObserver(show);
    watch.observe(form, { subtree: true, attributeFilter: ["aria-expanded"] });
    return () => watch.disconnect();
  }, [now, at]);
  return shown;
}

/** Goes under the title. `act` is what to do with one of them instead of writing a new one. */
export function LikeIt(p: { act?: (ticket: string) => ReactNode }) {
  const { at, title } = useTitle();
  const like = useRead("tickets.like", { title }, title.includes(" ")).data?.tickets;
  const found = useBetweenChoices(title.includes(" ") ? like : undefined, at) ?? [];
  return (
    <div ref={at} role="status" className="like-it">
      {found.length > 0 && (
        <>
          <p className="muted small">{t("Is it one of these?")}</p>
          <ul className="plain">
            {found.map(({ ticket: x }) => (
              <li key={x.id}>
                <Reference subject={`ticket:${x.id}`} />
                {p.act?.(x.id)}
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
