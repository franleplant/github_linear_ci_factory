import { useQueries } from "@tanstack/react-query";
import { Bot, Hand, MessageCircleQuestion, Search, Settings2 } from "lucide-react";
import { type ReactNode, useDeferredValue, useEffect, useId, useState } from "react";
import { useNavigate } from "react-router";
import { useRead } from "../api/client";
import { useSaying } from "../areas/agents/saying";
import { useAsking } from "../areas/search/Answer";
import { useTelling } from "../areas/search/Suggestion";
import { fromServer, t } from "../text";
import { Dialog, Keys, RefusalText } from "../ui";
import { useCommands } from "../ui/commands";
import { pasted } from "../ui/said";
import { type Found, useGlance, useKinds, useViewed } from "../ui/things";

type Line = { id: string; group: string; name: string; icon?: ReactNode; keys?: string | undefined; end?: ReactNode; run: () => void };

/** Every word has to appear, in any order. */
const fits = (name: string, words: string[]): boolean => words.every((w) => name.toLowerCase().includes(w));

/** The one box to ask or tell (NAV-12): reaches any page, action and object (NAV-7), answers questions (NAV-6), and finds the action that someone's words mean. */
export function CommandMenu(p: { open: boolean; onClose: () => void }) {
  return (
    <Dialog open={p.open} label={t("Command menu")} onClose={p.onClose} bare>
      <Inside onClose={p.onClose} />
    </Dialog>
  );
}

function Inside(p: { onClose: () => void }) {
  const go = useNavigate();
  const id = useId();
  const commands = useCommands();
  const kinds = useKinds();
  const [text, setText] = useState("");
  const [at, setAt] = useState(0);
  const wanted = useDeferredValue(text.trim());
  const asking = useAsking();
  const telling = useTelling();
  const saying = useSaying();
  const about = useViewed();
  const model = useRead("search.questions", {}).data?.ready;
  // One word is something to look for. More can be a question or something to do.
  const question = text.trim().includes(" ") ? text.trim() : "";
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);

  const answers = useQueries({
    queries: kinds
      .filter((k) => k.find)
      .map((k) => ({
        queryKey: ["find", k.kind, wanted],
        queryFn: async () => (await k.find?.(wanted)) ?? [],
        enabled: wanted.length > 1,
        staleTime: 10_000,
      })),
  });
  // Each area gives what it has at hand, at once and with what was made just now. Everything else
  // is found by the search of everything, however old it is. Its first page has what fits best, and
  // the last line of the menu leads to the rest.
  const further = useRead("search.find", { text: wanted, about: about ?? null, limit: 20 }, wanted.length > 1);
  // Any object also by its name or its address, whole as someone passed it on.
  const named = pasted(wanted, kinds) ?? { subject: wanted };
  const glance = useGlance(named.subject).data;
  const settings = (useRead("settings.list", { words: wanted }, wanted.length > 2).data?.groups ?? []).flatMap((g) => g.settings);
  const searching = further.isFetching || answers.some((a) => a.isFetching);

  const seen = new Set<string>();
  const lines: Line[] = [...commands]
    .reverse()
    .filter((c) => fits(c.name, words) && !seen.has(c.name) && seen.add(c.name))
    .map((c) => ({ ...c, group: c.id.startsWith("go:") ? t("Go to") : c.id.startsWith("set:") ? t("Settings") : t("On this page") }));
  const order = [t("On this page"), t("Go to"), t("Settings")];
  // What came last is nearest on the page itself. Places keep the order of the menu at the side.
  const place = (l: Line) => (l.group === order[0] ? 0 : commands.findLastIndex((c) => c.id === l.id));
  lines.sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group) || place(a) - place(b));
  for (const s of settings.slice(0, 4))
    lines.push({ id: `setting:${s.id}`, group: t("Settings"), name: fromServer(s.name), icon: <Settings2 aria-hidden="true" />, end: s.now ? fromServer(s.now.value) : undefined, run: () => void go(s.address ?? `/settings?find=${encodeURIComponent(wanted)}`) });
  const found = new Map<string, Found>();
  if (glance) found.set(named.subject, { subject: named.subject, ...glance });
  for (const f of [...answers.flatMap((a) => a.data ?? []), ...(further.data?.items ?? [])]) {
    // An agent is a member too. Its own page has more.
    const agent = f.subject.replace(/^member:/, "agent:");
    if (!found.has(f.subject) && !found.has(agent)) found.set(f.subject, f);
  }
  for (const f of found.values()) {
    const kind = kinds.find((k) => f.subject.startsWith(`${k.kind}:`));
    if (!kind) continue;
    const name = f.subject.slice(kind.kind.length + 1);
    const part = f.subject === named.subject && named.part;
    lines.push({ id: f.subject, group: t("Found"), name: f.title, icon: <kind.icon aria-hidden="true" />, end: f.status, run: () => void go(kind.to(name) + (part ? `#${part}` : "")) });
  }
  const group = t("Ask or tell");
  if (question && model) {
    const ask = { id: "ask", group, name: t("Ask “{text}”", { text: question }), icon: <MessageCircleQuestion aria-hidden="true" />, run: () => undefined };
    const tell = { id: "tell", group, name: t("Do “{text}”", { text: question }), icon: <Hand aria-hidden="true" />, end: t("Shown to you first"), run: () => undefined };
    // Both are always there. This only decides which one Enter takes.
    lines.push(...(/[?？؟]$/.test(question) ? [ask, tell] : [tell, ask]));
  }
  // It has a model of its own, whether or not this box may ask one.
  if (question && saying.to) lines.push({ id: "say", group, name: t("Tell {name} “{text}”", { name: saying.to, text: question }), icon: <Bot aria-hidden="true" />, end: t("Your own agent"), run: () => undefined });
  if (wanted)
    lines.push({
      id: "search",
      group: t("Look further"),
      name: t("Search everything for “{text}”", { text: text.trim() }),
      icon: <Search aria-hidden="true" />,
      run: () => void go(`/search?q=${encodeURIComponent(text.trim())}`),
    });
  const chosen = Math.min(at, lines.length - 1);
  useEffect(() => {
    document.getElementById(`${id}-${chosen}`)?.scrollIntoView({ block: "nearest" });
  }, [chosen, id]);

  const run = (line: Line | undefined) => {
    if (!line) return;
    // It stays open until the words have arrived, so that a refusal is seen.
    if (line.id === "ask") return asking.ask(question, { about, then: p.onClose });
    if (line.id === "tell") return telling.tell(question, { about, then: p.onClose });
    if (line.id === "say") return saying.say(question, p.onClose);
    p.onClose();
    // After the menu has given back the focus, so that what opens next can take it.
    setTimeout(line.run, 0);
  };
  return (
    <div className="command-menu">
      <div className="find">
        <Search aria-hidden="true" />
        <input
          autoFocus
          role="combobox"
          aria-expanded="true"
          aria-controls={`${id}-list`}
          aria-activedescendant={lines.length ? `${id}-${chosen}` : undefined}
          aria-label={t("Find, do or ask")}
          placeholder={t("Find, do or ask")}
          value={text}
          dir="auto"
          onChange={(e) => {
            setText(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") setAt((chosen + 1) % Math.max(lines.length, 1));
            else if (e.key === "ArrowUp") setAt((chosen - 1 + lines.length) % Math.max(lines.length, 1));
            else if (e.key === "Enter" && !e.nativeEvent.isComposing) run(lines[chosen]);
            else return;
            e.preventDefault();
          }}
        />
      </div>
      <div role="listbox" id={`${id}-list`} aria-label={t("Results")} className="results">
        {lines.map((line, i) => (
          <div key={line.id}>
            {line.group !== lines[i - 1]?.group && (
              <p className="group" aria-hidden="true">
                {line.group}
              </p>
            )}
            <div
              role="option"
              id={`${id}-${i}`}
              aria-selected={i === chosen}
              data-subject={line.id}
              className="option"
              onPointerMove={() => i !== chosen && setAt(i)}
              onClick={() => run(line)}
            >
              {line.icon ?? <span className="no-icon" />}
              <span dir="auto">{line.name}</span>
              <span className="small">
                {line.end}
                {line.keys && <Keys keys={line.keys} />}
              </span>
            </div>
          </div>
        ))}
      </div>
      <RefusalText error={asking.error ?? telling.error ?? saying.error} />
      {question && model === false && !saying.to && <p className="muted small asking-off">{t("This finds things and runs commands by name. To ask or tell in your own words, an administrator has to connect a model.")}</p>}
      {lines.length === 0 && (
        <p className="nothing" role="status">
          {searching ? t("Looking") : t("Nothing matches. Try fewer or other words.")}
        </p>
      )}
    </div>
  );
}
