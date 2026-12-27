import { X } from "lucide-react";
import type { ReactNode } from "react";
import { Dialog as Box, Heading, Modal, ModalOverlay } from "react-aria-components";
import { t } from "../text";
import { NamesLead } from "./who";

/** Something that takes over until it is closed. Escape and a click outside close it. */
export function Dialog(p: {
  open: boolean;
  /** Its heading, or only its name for screen readers with `bare`. */
  label: string;
  onClose: () => void;
  children: ReactNode;
  bare?: boolean;
  wide?: boolean;
  /** For a question that must be answered: a click outside does not close it. */
  alert?: boolean;
}) {
  return (
    <ModalOverlay
      className="overlay"
      isOpen={p.open}
      isDismissable={!p.alert}
      onOpenChange={(open) => {
        if (!open) p.onClose();
      }}
    >
      <Modal className={p.wide ? "modal wide" : "modal"}>
        <Box className="dialog" role={p.alert ? "alertdialog" : "dialog"} {...(p.bare ? { "aria-label": p.label } : {})}>
          {!p.bare && (
            <header>
              <Heading slot="title">{p.label}</Heading>
              <button type="button" className="icon-button" aria-label={t("Close")} onClick={p.onClose}>
                <X aria-hidden="true" />
              </button>
            </header>
          )}
          <NamesLead value={false}>{p.children}</NamesLead>
        </Box>
      </Modal>
    </ModalOverlay>
  );
}
