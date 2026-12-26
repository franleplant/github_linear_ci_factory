// Saying in your own words what a workflow or an agent should do. A model writes the text, and the
// editor below takes it like something typed: nothing is saved until the person saves it (FAC-1, WF-4).
import { Sparkles } from "lucide-react";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Scope } from "../../api/ops.gen";
import { fromServer, rich, t } from "../../text";
import { Form, RefusalText, SelectField, TextField } from "../../ui";
import { dollars } from "./parts";

type Props = {
  what: "workflow" | "agent";
  place?: Scope;
  /** Nothing was made yet. */
  isNew: boolean;
  /** What there is now. */
  text: string;
  onText: (text: string) => void;
  /** What it should do, if someone said it already. */
  wish?: string;
  /** Say nothing where no model can write it, because there are other ways to begin beside it. */
  quiet?: boolean;
};

export function Describe(p: Props) {
  const [draft, setDraft] = useState<string>();
  // The draft that was taken, and what it replaced, with what was typed while it was being written.
  const [taken, setTaken] = useState<{ draft: string; before: string }>();
  const read = useRead("agents.get_draft", { draft: draft ?? "" }, draft !== undefined);
  const now = read.data?.id === draft ? read.data : undefined;
  const providers = useRead("providers.list", {}).data?.items;
  const allowed = useRead("providers.uses", {}).data?.items.find((x) => x.what === "drafts")?.on;
  const models = (providers ?? []).flatMap((x) => x.models);
  const { isNew, onText, text } = p;
  // Whoever draws it by hand has no need of it above the drawing.
  const [asked, setAsked] = useState(false);
  useEffect(() => {
    if (now?.state !== "ready" || taken?.draft === now.id) return;
    setTaken({ draft: now.id, before: isNew ? "" : text });
    onText(now.text);
  }, [now, taken, isNew, text, onText]);
  if (p.quiet && draft === undefined && (providers?.length === 0 || allowed === false)) return null;
  if (p.quiet && draft === undefined && !isNew && !asked)
    return (
      <button type="button" className="button quiet describe-ask" onClick={() => setAsked(true)}>
        <Sparkles aria-hidden />
        {t("Say it in your own words")}
      </button>
    );
  // Without a model nobody writes it, so there is nothing to fill in yet.
  if (providers?.length === 0 && draft === undefined)
    return <p className="muted">{rich("A model can write this from a sentence of yours. {connect} first.", { connect: <Link key="to" to="/agents/models">{t("Connect a model")}</Link> })}</p>;
  // Said before someone has written the sentence, and not after.
  if (allowed === false && draft === undefined)
    return <p className="muted">{rich("A model could write this from a sentence of yours, but drafts may not use one here. Whoever manages the organization turns that on under {models}.", { models: <Link key="to" to="/agents/models">{t("Models")}</Link> })}</p>;
  const writing = draft !== undefined && !read.error && (!now || now.state === "writing");
  return (
    <section className="describe" aria-label={t("Describe it")}>
      {writing ? (
        <p role="status" className="describe-writing">
          <Sparkles aria-hidden />
          {now ? t("{model} is writing it. You can look at it before anything is saved.", { model: now.model }) : t("It is being written.")}
        </p>
      ) : (
        <Form
          key={taken?.draft}
          op="agents.draft"
          submit={isNew ? t("Write it") : t("Change it")}
          input={(f) => ({ what: p.what, ...(p.place ? { place: p.place } : {}), ...(isNew ? {} : { text }), wish: String(f.get("wish")), ...(f.get("model") ? { model: String(f.get("model")) } : {}) })}
          onDone={(d) => setDraft(d.id)}
        >
          <TextField name="wish" {...(p.wish ? { defaultValue: p.wish } : {})} rows={2} required maxLength={4000} label={isNew ? t("Say what it should do") : t("Say what should change")} hint={p.what === "workflow" ? t("In your own words: what starts it, what should happen, and who should hear about it.") : t("In your own words: what its work is, where, and what it should leave alone.")} />
          {models.length > 1 && <SelectField name="model" label={t("Model that writes it")} options={models.map((m) => ({ value: m.name, name: m.title || m.name }))} />}
        </Form>
      )}
      <RefusalText error={read.error} />
      {now && now.state !== "writing" && (
        <div role="status" className="describe-said">
          {now.state === "failed" ? <p className="refusal">{fromServer(now.said)}</p> : <p dir="auto">{now.said}</p>}
          <p className="small muted">{t("Written by {model} for {cost}", { model: now.model, cost: dollars(now.cost) })}</p>
          {now.state === "ready" && taken?.before && (
            <button
              type="button"
              className="button"
              onClick={() => {
                onText(taken.before);
                setDraft(undefined);
              }}
            >
              {t("Put back what was there")}
            </button>
          )}
        </div>
      )}
    </section>
  );
}
