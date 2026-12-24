() => {
  const kinds = "a[href], button, input:not([type=hidden]), select, textarea, summary, [contenteditable=true], [role=button], [role=link], [role=tab], [role=checkbox], [role=radio], [role=switch], [role=menuitem], [role=option], [role=combobox]";
  const seen = (e) => {
    const b = e.getBoundingClientRect();
    return b.width > 0 && b.height > 0 && getComputedStyle(e).visibility !== "hidden";
  };
  const short = (s, most = 100) => {
    const all = (s ?? "").replace(/\s+/g, " ").trim();
    return all.length > most ? `${all.slice(0, most)}…` : all;
  };
  const name = (e) => {
    const by = (e.getAttribute("aria-labelledby") ?? "").split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? "").join(" ");
    const labels = [...(e.labels ?? [])].map((l) => l.innerText).join(" ");
    const image = e.querySelector?.("img[alt]")?.alt;
    const button = /^(submit|button|reset)$/.test(e.type ?? "") ? e.value : "";
    return short(e.getAttribute("aria-label") || by || labels || (e.matches("select, input, textarea") ? "" : e.innerText) || button || e.placeholder || e.title || image || e.getAttribute("name"));
  };
  const what = (e) => {
    const role = e.getAttribute("role");
    if (role) return role;
    if (e.matches("a")) return "link";
    if (e.matches("select")) return "choice";
    if (e.matches("input[type=checkbox], input[type=radio]")) return e.type;
    if (e.matches("input[type=submit], input[type=button], button, summary")) return "button";
    return "field";
  };
  const all = () => [...document.querySelectorAll(kinds)].filter(seen);
  const state = (e) => {
    const says = [];
    if (e.matches("input[type=checkbox], input[type=radio]") ? e.checked : e.getAttribute("aria-checked") === "true") says.push("chosen");
    if (e.matches("select")) says.push(`now "${short(e.selectedOptions[0]?.label)}", of: ${[...e.options].slice(0, 12).map((o) => short(o.label, 40)).join(", ")}`);
    // What is in a password field is nobody's business.
    else if (e.matches("input:not([type=checkbox]):not([type=radio]):not([type=password]), textarea") && e.value) says.push(`holds "${short(e.value)}"`);
    if (e.disabled || e.getAttribute("aria-disabled") === "true") says.push("cannot be used");
    return says.length > 0 ? `, ${says.join(", ")}` : "";
  };
  const thing = (on, to) => {
    const some = to === "type" ? all().filter((e) => e.matches("input, textarea, select, [contenteditable=true], [role=combobox]")) : all();
    if (/^\d+$/.test(on)) return all()[Number(on) - 1];
    if (/^[#.[]/.test(on)) {
      try {
        return document.querySelector(on);
      } catch {
        return undefined;
      }
    }
    const wanted = on.toLowerCase();
    const called = some.map((e) => [e, name(e).toLowerCase()]);
    const found = called.find(([, n]) => n === wanted) ?? called.find(([, n]) => n.includes(wanted));
    if (found || to === "type") return found?.[0];
    // Anything else with this text and nothing smaller inside that has it.
    return [...document.querySelectorAll("body *")].reverse().find((e) => seen(e) && (e.innerText ?? "").toLowerCase().includes(wanted));
  };
  return {
    look: (most, letters) => {
      const things = all();
      const text = (document.body?.innerText ?? "").replace(/\n{3,}/g, "\n\n").trim();
      return {
        title: short(document.title, 200),
        address: location.href,
        things: things.slice(0, most).map((e) => `${what(e)} "${name(e)}"${state(e)}`),
        more: Math.max(0, things.length - most),
        text: text.length > letters ? `${text.slice(0, letters)}\n(${text.length - letters} more letters. Scroll or look for something exact.)` : text,
      };
    },
    find: (on, to) => {
      const e = thing(on, to);
      if (!e) return null;
      e.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
      const b = e.getBoundingClientRect();
      return { x: b.x + b.width / 2, y: b.y + b.height / 2, select: e.matches("select") };
    },
    choose: (on, text) => {
      const e = thing(on, "type");
      const o = [...e.options].find((x) => x.label.trim() === text) ?? [...e.options].find((x) => x.value === text);
      if (!o) throw new Error("no such option");
      e.value = o.value;
      for (const kind of ["input", "change"]) e.dispatchEvent(new Event(kind, { bubbles: true }));
      return true;
    },
    clear: (on) => {
      const e = thing(on, "type");
      e?.focus();
      if (e?.select) e.select();
      else if (e) getSelection()?.selectAllChildren(e);
      return true;
    },
    shows: (text) => (document.body?.innerText ?? "").toLowerCase().includes(text.toLowerCase()),
    scroll: (to) => {
      const by = innerHeight * 0.8;
      if (to === "top") scrollTo(0, 0);
      else if (to === "bottom") scrollTo(0, document.documentElement.scrollHeight);
      else scrollBy(0, to === "up" ? -by : by);
      return true;
    },
    quiet: () => {
      const last = performance.getEntriesByType("resource").reduce((n, e) => Math.max(n, e.responseEnd), 0);
      return document.readyState === "complete" && performance.now() - last > 300;
    },
  };
}
