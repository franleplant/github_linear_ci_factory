// The machines that do the work (CI-15).
import { useEffect, useState } from "react";
import { org, useAll, useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Act, Dialog, FormButton, Loaded, Notice, Reference, Row, Rows, SelectField, StatusMark, Tag, TextField, Time } from "../../ui";
import { PlaceField, PlaceName, useWhere } from "./common";

const hex = (bytes: Uint8Array): string => [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
const newKey = (): string => hex(crypto.getRandomValues(new Uint8Array(32)));
const hashOf = async (key: string): Promise<string> => hex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(key))));

const answers = (all: Ops["machines.list"]["output"] | undefined, id?: string): boolean => all?.items.some((m) => m.machine.id === id && m.answering) ?? false;

/** The key is made here and shown once. Only its hash is sent. */
function AddMachine() {
  const [made, setMade] = useState<{ key: string; hash: string }>();
  const [added, setAdded] = useState<{ id: string; key: string }>();
  useEffect(() => {
    if (made) return;
    const key = newKey();
    void hashOf(key).then((hash) => setMade({ key, hash }));
  }, [made]);
  // The first page is enough: with more machines than that, nobody attaches their first.
  const works = useRead("machines.list", {}, Boolean(added), (now) => !answers(now, added?.id)).data;
  const there = answers(works, added?.id);
  const [system, setSystem] = useState("linux");
  const start = added && `runner start --server ${location.origin} --org ${org()} --machine ${added.id}`;
  const command = added && (system === "windows" ? `$env:RUNNER_KEY="${added.key}"; ${start}` : `RUNNER_KEY=${added.key} ${start}`);
  return (
    <>
      <FormButton
        op="machines.add"
        input={(form) => ({ place: String(form.get("place")), name: String(form.get("name")), group: String(form.get("group") ?? ""), hash: made?.hash ?? "" })}
        onDone={(m) => {
          if (made) setAdded({ id: m.id, key: made.key });
          setMade(undefined);
        }}
      >
        <PlaceField hint={t("It does work for this place only. The organization means for everyone.")} />
        <TextField name="name" label={t("Name")} required autoFocus />
        <TextField name="group" label={t("Group")} hint={t("Steps can ask for it, such as gpu. They can always ask for what the machine is, such as linux-arm64.")} mono />
      </FormButton>
      <Dialog open={Boolean(added)} label={t("Start the runner on it")} onClose={() => setAdded(undefined)} alert wide>
        <div className="dialog-body">
          <p>{t("Run this on the machine. It only makes connections outward. The key is shown once, and cannot be read again.")}</p>
          <SelectField
            name="system"
            label={t("Its system")}
            options={[
              { value: "linux", name: "Linux" },
              { value: "macos", name: "macOS" },
              { value: "windows", name: "Windows" },
            ]}
            defaultValue={system}
            onChange={setSystem}
          />
          {system === "linux" ? (
            <p>{t("Every step gets a container of its own there.")}</p>
          ) : (
            <p>{t("There are no containers there. Steps run directly, can do what the user who starts this can, and can read the machine's key. Give it a user of its own, on a machine that has nothing else. Only workflows get there that name it in may.directly.")}</p>
          )}
          <pre className="output command">{command}</pre>
          <p>
            <a href="/help/guide/machines" target="_blank" rel="noreferrer">{t("Where the runner program comes from")}</a>
          </p>
          <p role="status">
            <StatusMark mark={there ? "done" : "dashed"} tone={there ? "good" : "wait"}>{there ? t("It answers, and can take work") : t("Waiting for it to answer")}</StatusMark>
          </p>
          <div className="end">
            <button type="button" className={there ? "button" : "button primary"} onClick={() => command && void navigator.clipboard.writeText(command)}>
              {t("Copy the command")}
            </button>
            <button type="button" className={there ? "button primary" : "button"} onClick={() => setAdded(undefined)}>
              {there ? t("Done") : t("I have it")}
            </button>
          </div>
        </div>
      </Dialog>
    </>
  );
}

export function Machines() {
  const place = useWhere();
  const read = useAll("machines.list", place ? { place } : {});
  return (
    <>
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={t("No machine is attached")}>
              <p>{t("Commands and agents run on machines that you attach. Until there is one, their steps wait.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <Rows label={t("Machines")}>
            {r.items.map(({ machine: m, answering, doing }) => (
              <Row
                key={m.id}
                title={m.name}
                lead={<span className="workflows-lead">{answering ? (
                  <StatusMark mark={doing.length ? "half" : "done"} tone={doing.length ? "active" : "good"}>
                    {doing.length ? t("Working") : t("Ready")}
                  </StatusMark>
                ) : (
                  <StatusMark mark={m.seen_at ? "failed" : "dashed"} tone={m.seen_at ? "bad" : "wait"}>
                    {m.seen_at ? t("Not answering") : t("Never started")}
                  </StatusMark>
                )}</span>}
                meta={<span className="run-meta">
                  {doing.slice(0, 2).map((s) => (
                    <Reference key={`${s.run}-${s.at}-${s.item}`} subject={`run:${s.run}`} plain />
                  ))}
                  {doing.length > 2 && <span>{plural(doing.length - 2, { one: "and {n} more", other: "and {n} more" })}</span>}
                  {m.group && (
                    <Tag>
                      <bdi>{m.group}</bdi>
                    </Tag>
                  )}
                  {m.is && m.group !== `${m.is.system}-${m.is.processor}` && (
                    <Tag>
                      <bdi>{`${m.is.system}-${m.is.processor}`}</bdi>
                    </Tag>
                  )}
                  {m.is?.bare && <Tag tone="wait">{t("No containers")}</Tag>}
                  {m.is && <span>{t("{processors}, {memory} GB", { processors: plural(m.is.processors, { one: "{n} processor", other: "{n} processors" }), memory: number(Math.ceil(m.is.memory / 1024)) })}</span>}
                  {!place && <PlaceName scope={m.place} />}
                  {m.seen_at > 0 && !answering && <Time at={m.seen_at} />}
</span>}
                actions={<Act op="machines.remove" input={{ machine: m.id }} label={t("Detach")} />}
              />
            ))}
          </Rows>
        )}
      </Loaded>
      <div>
        <AddMachine />
      </div>
    </>
  );
}
