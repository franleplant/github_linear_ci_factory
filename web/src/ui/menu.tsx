import { Ellipsis } from "lucide-react";
import type { ReactNode } from "react";
import { Button, Menu as Items, MenuItem, MenuTrigger, Popover } from "react-aria-components";
import { t } from "../text";

export type Choice = { name: string; icon?: ReactNode; note?: string; chosen?: boolean; run: () => void };

/** Further choices behind one button. Put the main action beside it and not inside. */
export function Menu(p: { label?: string; button?: ReactNode; className?: string; /** Reached in another way than with Tab. */ offTab?: boolean; choices: Choice[] }) {
  const name = p.label ?? t("More");
  return (
    <MenuTrigger>
      <Button excludeFromTabOrder={p.offTab ?? false} className={p.className ?? (p.button ? "button" : "icon-button")} {...(p.button ? {} : { "aria-label": name })}>
        {p.button ?? <Ellipsis aria-hidden="true" />}
      </Button>
      <Popover className="popover">
        <Items className="options" aria-label={name}>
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
