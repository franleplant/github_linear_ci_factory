// Taking back what an agent did since a time, in one step and for one reason (FAC-36, QUAL-11). What stands against
// taking something back is said beside it.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { MadeByAgent, Ops, TakenBackBy } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { Dialog, Form, Loaded, Reference, SelectField, TextField, Who } from "../../ui";

type WorkTakenBack = Ops["fleet.take_back"]["output"];
const DAY = 86_400_000;
const order: TakenBackBy[] = ["revert", "close", "cancel", "reopen", "go_back", "put_away", "retire"];
function becomes(how: TakenBackBy): string {
  switch (how) {
    case "revert":
      return t("Merged. A new pull request takes each back");
    case "close":
      return t("Open pull requests. They are closed");
    case "cancel":
      return t("Tickets it made. They are cancelled");
    case "reopen":
      return t("Tickets it closed. They open again");
    case "go_back":
      return t("Documents it changed. They say again what they said before");
    case "put_away":
      return t("Documents it began. They are put away");
    case "retire":
      return t("Facts it saved. They no longer count");
    case "look":
      return t("Tickets it changed");
  }
}

export function TakeBack(p: { agent: string; name: string; /** It is not paused. */ goesOn: boolean; mayPause: boolean }) {
  const [open, setOpen] = useState(false);
  const close = () => setOpen(false);
  return (
    <>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {t("Take back")}
      </button>
      <Dialog open={open} label={t("Take back what {name} did", { name: p.name })} onClose={close}>
        <Since {...p} onClose={close} />
      </Dialog>
    </>
  );
}
function Since(p: Parameters<typeof TakeBack>[0] & { onClose: () => void }) {
  const [now] = useState(() => Date.now());
  const [days, setDays] = useState("2");
  const [took, setTook] = useState<WorkTakenBack>();
  const since = now - Number(days) * DAY;
  const read = useRead("fleet.made", { agent: p.agent, since });
  if (took) return <Took took={took} onClose={p.onClose} />;
  return (
    <>
      <div className="dialog-body take-back-since">
      {p.goesOn && <p className="muted">{p.mayPause ? t("It goes on working. Pause it first if it would do the same again.") : t("It goes on working. Whoever answers for it can pause it first.")}</p>}
      <SelectField
        name="since"
        label={t("Since")}
        defaultValue={days}
        onChange={setDays}
        options={[
          { value: "1", name: t("A day ago") },
          { value: "2", name: t("Two days ago") },
          { value: "7", name: t("A week ago") },
          { value: "28", name: t("Four weeks ago") },
        ]}
      />
      </div>
      <Loaded read={read}>{(x) => <Choose key={days} {...p} since={since} things={x.things} messages={x.messages} more={x.more} onDone={setTook} />}</Loaded>
    </>
  );
}

function Choose(p: { agent: string; since: number; things: MadeByAgent[]; messages: number; more: boolean; onClose: () => void; onDone: (took: WorkTakenBack) => void }) {
  const [on, setOn] = useState<Set<string>>(new Set());
  const can = p.things.filter((x) => !x.cannot && !x.taken_by);
  const chosen = can.filter((x) => on.has(x.about));
  const toggle = (x: MadeByAgent, yes: boolean) => {
    const next = new Set(on);
    // What goes only together is chosen together.
    const walk = (about: string) => {
      const before = next.has(about);
      if (yes) next.add(about);
      else next.delete(about);
      if (before === yes) return;
      if (yes) {
        can.filter((o) => o.about === about && o.with).forEach((o) => walk(o.with!));
        // A ticket that the change finished would open again. Whoever wants that leaves it out.
        can.filter((o) => o.with === about && o.how === "cancel" && x.about === about).forEach((o) => next.add(o.about));
      }
      else can.filter((o) => o.with === about).forEach((o) => walk(o.about));
    };
    walk(x.about);
    setOn(next);
  };
  const cannot = p.things.filter((x) => x.cannot && !x.taken_by);
  const going = p.things.filter((x) => x.taken_by);
  const rest = (
    <>
      {going.length > 0 && (
        <div className="belief-stage">
          <p className="muted small">{t("On its way back, once these merge")}</p>
          <ul className="plain">
            {going.map((x) => (
              <li key={x.about}>
                <Reference subject={x.taken_by!} plain />
              </li>
            ))}
          </ul>
        </div>
      )}
      {cannot.length > 0 && (
        <div className="belief-stage">
          <p className="muted small">{t("For you to look at")}</p>
          <ul className="plain take-back-left">
            {cannot.map((x) => (
              <li key={x.about}>
                <Reference subject={x.about} title={x.title} plain />
                <span className="muted small">
                  {fromServer(x.cannot!)}
                  {(x.built_on ?? []).map((b) => (
                    <span key={b}>
                      {" "}
                      <Reference subject={b} plain />
                    </span>
                  ))}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
      {p.messages > 0 && <p className="muted small">{plural(p.messages, { one: "{n} message or comment of it stays.", other: "{n} messages and comments of it stay." })}</p>}
      {p.more && <p className="muted small">{t("It did more than was looked through. Choose a shorter time.")}</p>}
    </>
  );
  if (can.length === 0) {
    return (
      <div className="dialog-body">
        <p>{p.things.length === 0 ? t("It made and changed nothing that you can see since then.") : t("Nothing of it can be taken back here.")}</p>
        {rest}
      </div>
    );
  }
  return (
    <Form
      op="fleet.take_back"
      // What someone took back meanwhile is refused.
      editing={undefined}
      submit={chosen.length === 0 ? t("Take back") : plural(chosen.length, { one: "Take back {n}", other: "Take back {n}" })}
      input={(form) => ({ agent: p.agent, since: p.since, things: chosen.map((x) => x.about), reason: String(form.get("reason")) })}
      onCancel={p.onClose}
      onDone={p.onDone}
    >
      <fieldset className="beliefs">
        <legend className="unseen">{t("What it made and changed")}</legend>
        {can.length > 1 && (
          <div className="belief">
            <input type="checkbox" id="take-all" checked={chosen.length === can.length} onChange={(e) => setOn(new Set(e.target.checked ? can.map((x) => x.about) : []))} />
            <label htmlFor="take-all">{t("All {n}", { n: can.length })}</label>
          </div>
        )}
        {order.map((how) => {
          const all = can.filter((x) => x.how === how);
          if (all.length === 0) return null;
          return (
            <div key={how} className="belief-stage">
              <p className="muted small">{becomes(how)}</p>
              {all.map((x) => (
                <div key={x.about} className="belief">
                  <input type="checkbox" id={`take-${x.about}`} checked={on.has(x.about)} onChange={(e) => toggle(x, e.target.checked)} />
                  <label htmlFor={`take-${x.about}`}>
                    <bdi>{x.title}</bdi>
                    {x.how === "cancel" && x.with && <span className="muted small"> · {t("Done. Left out, it opens again once the change is gone")}</span>}
                    {x.held_by && x.held_by !== p.agent && <span className="muted small"> · {rich("{who} works on it", { who: <Who key="who" id={x.held_by} /> })}</span>}
                  </label>
                  <Link to={`/at/${x.about}`} className="small" aria-label={t("Open {title}", { title: x.title })}>
                    {t("Open")}
                  </Link>
                </div>
              ))}
            </div>
          );
        })}
      </fieldset>
      {rest}
      <TextField name="reason" label={t("Why")} hint={t("It stands on everything that is taken back.")} maxLength={500} required />
    </Form>
  );
}

function Took(p: { took: WorkTakenBack; onClose: () => void }) {
  const { done, pulls } = p.took;
  return (
    <div className="dialog-body">
      {done > 0 && <p>{plural(done, { one: "{n} thing is taken back.", other: "{n} things are taken back." })}</p>}
      {pulls.length > 0 && (
        <>
          <p>{plural(pulls.length, { one: "This pull request has to merge before the change is gone:", other: "These pull requests have to merge before the changes are gone, in this order:" })}</p>
          <ol className="plain">
            {pulls.map((x) => (
              <li key={x}>
                <Reference subject={x} plain />
              </li>
            ))}
          </ol>
        </>
      )}
      <button type="button" className="button primary" onClick={p.onClose}>
        {t("Close")}
      </button>
    </div>
  );
}
