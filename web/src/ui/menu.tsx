import { Ellipsis } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Button, Menu as Items, MenuItem, MenuTrigger, Popover } from "react-aria-components";
import { t } from "../text";
import { useCommand } from "./commands";

export type Choice = { name: string; icon?: ReactNode; note?: string; chosen?: boolean; run: () => void };

/**
 * Further choices behind one button. Put the main action beside it and not inside. With `keys` it
 * opens from the keyboard, and it is in the command menu under its label.
 */
export function Menu(p: { label?: string; button?: ReactNode; className?: string; keys?: string; /** Reached in another way than with Tab. */ offTab?: boolean; choices: Choice[] }) {
  const name = p.label ?? t("More");
  const id = useId();
  const [open, setOpen] = useState(false);
  useCommand(p.label && p.keys ? { id: `menu:${p.label}`, name, keys: p.keys, run: () => setOpen(true) } : null);
  return (
    <MenuTrigger isOpen={open} onOpenChange={setOpen}>
      <Button excludeFromTabOrder={p.offTab ?? false} className={p.className ?? (p.button ? "button" : "icon-button")} {...(p.keys ? { "aria-keyshortcuts": p.keys } : {})} {...(p.button ? {} : { "aria-label": name })} {...(p.button && p.label ? { "aria-describedby": `${id}-what` } : {})}>
        {p.button ?? <Ellipsis aria-hidden="true" />}
      </Button>
      {p.button && p.label && (
        <span id={`${id}-what`} hidden>
          {p.label}
        </span>
      )}
      <Popover className="popover">
        <span id={id} hidden>
          {name}
        </span>
        <Items className="options" aria-labelledby={id}>
          {p.choices.map((c) => (
            <MenuItem key={c.name} className="option" textValue={c.name} onAction={c.run}>
              {c.icon}
              <span>{c.name}</span>
              {c.chosen && <span className="muted small">{t("chosen")}</span>}
              {c.note && <span className="muted small">{c.note}</span>}
            </MenuItem>
          ))}
        </Items>
      </Popover>
    </MenuTrigger>
  );
}
