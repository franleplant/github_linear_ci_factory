import { type ReactNode, useEffect, useState } from "react";
import { type Refused, useStart } from "../../api/client";
import { t } from "../../text";
import { RefusalText, toast } from "../../ui";
import { useDraft } from "./talk";

/**
 * An answer to what is shown beside it, written without going there. It is the same draft as in the
 * conversation itself. `children` are what else can be done, after the button that sends it.
 */
export function Reply(p: { conversation: string; onSent: () => void; className: string; /** The class of the row of buttons. */ actions: string; children?: ReactNode }) {
  const start = useStart();
  const draft = useDraft(p.conversation);
  const [typed, setTyped] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Refused | null>(null);
  useEffect(() => {
    setTyped(null);
    setError(null);
  }, [p.conversation]);
  const text = typed ?? draft.saved;
  const ready = text.trim() !== "" && !busy;
  const send = async () => {
    if (!ready) return;
    setBusy(true);
    setError(null);
    try {
      await start("chat.post", { conversation: p.conversation, text: text.trim() });
      draft.save("");
      setTyped("");
      toast({ text: t("Sent"), to: `/at/${p.conversation.replace(/^thread:/, "message:")}` });
      p.onSent();
    } catch (e) {
      setError(e as Refused);
    } finally {
      setBusy(false);
    }
  };
  return (
    <form
      className={p.className}
      onSubmit={(e) => {
        e.preventDefault();
        void send();
      }}
    >
      <div className="field">
        <textarea
          rows={1}
          dir="auto"
          aria-label={t("Your answer")}
          placeholder={t("Your answer")}
          disabled={!draft.ready}
          value={text}
          onChange={(e) => {
            setTyped(e.target.value);
            draft.save(e.target.value);
          }}
          onKeyDown={(e) => {
            // As in a conversation: Enter sends, but not on a phone, where the button is close.
            if (e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing || matchMedia("(pointer: coarse)").matches) return;
            e.preventDefault();
            void send();
          }}
        />
      </div>
      {error && <RefusalText error={error} />}
      <div className={p.actions}>
        <button type="submit" className="button primary" aria-disabled={!ready} aria-busy={busy}>
          {t("Send")}
        </button>
        {p.children}
      </div>
    </form>
  );
}
