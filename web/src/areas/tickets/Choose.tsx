import { createContext, useContext } from "react";
import type { Brief } from "../../api/ops.gen";
import { t } from "../../text";

export type Chosen = { ids: Set<string>; toggle: (id: string, range: boolean) => void };
export const Choosing = createContext<Chosen | null>(null);

/** A box to choose a ticket with, where the list lets you. */
export function Choose(p: { ticket: Brief }) {
  const chosen = useContext(Choosing);
  if (!chosen) return null;
  return (
    <label className="choose">
      <input type="checkbox" data-ticket={p.ticket.id} checked={chosen.ids.has(p.ticket.id)} onChange={(e) => chosen.toggle(p.ticket.id, (e.nativeEvent as MouseEvent).shiftKey)} aria-label={t("Choose {title}", { title: p.ticket.title })} />
    </label>
  );
}
