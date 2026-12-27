import { Ellipsis } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { Autocomplete, Button, Input, Menu as Items, MenuItem, MenuTrigger, Popover, SearchField, useFilter } from "react-aria-components";
import { t } from "../text";
import { useCommand } from "./commands";
import { NamesLead } from "./who";

export type Choice = { name: string; icon?: ReactNode; note?: string; chosen?: boolean; run: () => void };

/** More than these are found by typing a part of the name. */
const AT_A_GLANCE = 12;

/**
 * Further choices behind one button. Put the main action beside it and not inside. With `keys` it
 * opens from the keyboard, and it is in the command menu under its label.
 */
export function Menu(p: { label?: string; button?: ReactNode; className?: string; keys?: string; /** Reached in another way than with Tab. */ offTab?: boolean; choices: Choice[] }) {
  const name = p.label ?? t("More");
  const id = useId();
  const [open, setOpen] = useState(false);
  const { contains } = useFilter({ sensitivity: "base" });
  useCommand(p.label && p.keys ? { id: `menu:${p.label}`, name, keys: p.keys, run: () => setOpen(true) } : null);
  const items = (
    <Items className="options" aria-labelledby={id} renderEmptyState={() => <p className="nothing">{t("Nothing matches.")}</p>}>
      {p.choices.map((c) => (
        <MenuItem key={c.name} className="option" textValue={c.name} onAction={c.run}>
          {c.icon}
          <span>{c.name}</span>
          {c.chosen && <span className="muted small">{t("chosen")}</span>}
          {c.note && <span className="muted small">{c.note}</span>}
        </MenuItem>
      ))}
    </Items>
  );
  return (
    <MenuTrigger isOpen={open} onOpenChange={setOpen}>
      <Button excludeFromTabOrder={p.offTab ?? false} className={p.className ?? (p.button ? "button" : "icon-button")} {...(p.keys ? { "aria-keyshortcuts": p.keys } : {})} {...(p.button ? {} : { "aria-label": name })} {...(p.button && p.label ? { "aria-describedby": `${id}-what` } : {})}>
        <NamesLead value={false}>{p.button ?? <Ellipsis aria-hidden="true" />}</NamesLead>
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
        {p.choices.length > AT_A_GLANCE ? (
          <Autocomplete filter={contains}>
            <SearchField className="options-find" aria-label={t("Type to find")} autoFocus>
              <Input placeholder={t("Type to find")} dir="auto" />
            </SearchField>
            {items}
          </Autocomplete>
        ) : (
          items
        )}
      </Popover>
    </MenuTrigger>
  );
}
