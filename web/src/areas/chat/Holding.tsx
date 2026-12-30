// Who has a question now: taking it, handing it on, and who answers for someone else (NAV-14).
import { Forward, Hand, Undo2 } from "lucide-react";
import { useId, useState } from "react";
import { useAll, useRead } from "../../api/client";
import type { DecisionOut } from "../../api/ops.gen";
import { dayAt, fullTime, t } from "../../text";
import { Act, Dialog, EVERYONE, Form, Loaded, Section, SelectField, TextField, useNames } from "../../ui";

/** The people who could answer instead of whoever is signed in. */
function useOthers() {
  const me = useRead("access.me", {}).data?.id;
  const all = useAll("access.members", EVERYONE).data?.items ?? [];
  return all.filter((m) => m.active && m.kind === "person" && m.id !== me).map((m) => ({ value: m.id, name: m.name }));
}

/** For an open question: whom it waits for, and what someone who may answer it can do besides. */
export function Holding(p: { out: DecisionOut }) {
  const { decision: d, waits_for, can_answer } = p.out;
  const me = useRead("access.me", {}).data;
  const name = useNames();
  const [handing, setHanding] = useState(false);
  const last = d.handed?.at(-1);
  const names = waits_for.map((w) => w.name).join(", ");
  const isMine = d.taken === me?.id;
  return (
    <div className="holding">
      <p className="muted small">
        {isMine ? t("You answer this.") : d.taken ? t("{who} answers this.", { who: names }) : names ? t("Waits for {names}.", { names }) : t("Anyone who can write here may answer.")}{" "}
        {last && (last.gone && last.from ? t("{who} was asked first, and is no longer here.", { who: name(last.from) }) : last.from ? t("{who} handed it on.", { who: name(last.from) }) : t("It moved on, because nobody took it."))} {last?.why && <bdi>{last.why}</bdi>}
      </p>
      {can_answer && me?.kind === "person" && (
        <p className="holding-does">
          {!d.taken && (waits_for.length !== 1 || waits_for[0]?.id !== me.id) && <Act op="decisions.take" input={{ decision: d.id }} label={t("I will answer this")} icon={Hand} />}
          {isMine && <Act op="decisions.give_back" input={{ decision: d.id }} icon={Undo2} />}
          <button type="button" className="button" aria-haspopup="dialog" onClick={() => setHanding(true)}>
            <Forward aria-hidden="true" />
            {t("Hand over")}
          </button>
        </p>
      )}
      <Dialog open={handing} label={t("Hand over")} onClose={() => setHanding(false)}>
        <HandOver id={d.id} onClose={() => setHanding(false)} />
      </Dialog>
    </div>
  );
}
function HandOver(p: { id: string; onClose: () => void }) {
  const others = useOthers();
  return (
    <Form op="decisions.hand_over" submit={t("Hand over")} onCancel={p.onClose} onDone={p.onClose} input={(f) => ({ decision: p.id, to: String(f.get("to")), why: String(f.get("why")) })}>
      <SelectField name="to" label={t("Who should answer instead")} options={others} />
      <TextField name="why" label={t("Why")} tell={t("What they should know. Everyone who sees the question sees this.")} maxLength={500} />
    </Form>
  );
}

/** Someone else answers for a while. It is on the page with the notification settings. */
export function StandIn() {
  const read = useRead("decisions.stand_ins", {});
  const [open, setOpen] = useState(false);
  const others = useOthers();
  const id = useId();
  return (
    <Section title={t("While you are away")}>
      <Loaded read={read}>
        {({ yours, others: mine }) => (
          <>
            <p className="muted" id={id}>
              {yours
                ? yours.agents
                  ? t("{who} answers your questions, and decides what your agents need, until {time}. You still can too.", { who: yours.to.name, time: fullTime(yours.until) })
                  : t("{who} answers your questions until {time}. You still can too. To let them decide what your agents need as well, choose again.", { who: yours.to.name, time: fullTime(yours.until) })
                : t("Another person can answer your questions and decide what your agents need, for as long as you choose.")}
            </p>
            {mine.map((s) => (
              <p key={s.member.id}>{t("You answer for {who} until {time}.", { who: s.member.name, time: fullTime(s.until) })}</p>
            ))}
            {yours ? (
              <p>
                <Act op="decisions.stand_in" input={{}} label={t("Answer myself again")} />
              </p>
            ) : (
              <p>
                <button type="button" className="button" aria-haspopup="dialog" aria-describedby={id} onClick={() => setOpen(true)}>
                  {t("Choose who answers")}
                </button>
              </p>
            )}
          </>
        )}
      </Loaded>
      <Dialog open={open} label={t("Choose who answers")} onClose={() => setOpen(false)}>
        <Form
          op="decisions.stand_in"
          submit={t("Let them answer")}
          onCancel={() => setOpen(false)}
          onDone={() => setOpen(false)}
          input={(f) => ({ to: String(f.get("to")), until: new Date(`${String(f.get("until"))}T23:59:59`).getTime() })}
        >
          <SelectField name="to" label={t("Who answers")} options={others} />
          <TextField name="until" type="date" label={t("Until the end of")} required defaultValue={dayAt(Date.now() + 7 * 86_400_000)} />
        </Form>
      </Dialog>
    </Section>
  );
}
