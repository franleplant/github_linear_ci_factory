// Says while a ticket is being written that there is one like it, so that nobody asks for the same twice.
import { type ReactNode, useEffect, useRef, useState } from "react";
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

/** Goes under the title. `act` is what to do with one of them instead of writing a new one. */
export function LikeIt(p: { act?: (ticket: string) => ReactNode }) {
  const { at, title } = useTitle();
  const found = useRead("tickets.like", { title }, title.includes(" ")).data?.tickets ?? [];
  return (
    <div ref={at} role="status" className="like-it">
      {title.includes(" ") && found.length > 0 && (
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
