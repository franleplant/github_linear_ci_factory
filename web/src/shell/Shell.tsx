import { type FormEvent, useEffect, useState } from "react";
import { Link, NavLink, Navigate, Route, Routes, useNavigate } from "react-router";
import { type Refused, org, signIn, signOut, useLive, useRead } from "../api/client";
import { areas } from "../areas";
import { Dialog, RefusalText } from "../ui";
import { Calls } from "../ui/Calls";
import "./shell.css";

function SignIn() {
  const [error, setError] = useState<Refused | null>(null);
  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    try {
      await signIn(String(form.get("org")).trim(), String(form.get("token")).trim());
      location.assign("/");
    } catch (e) {
      setError(e as Refused);
    }
  };
  return (
    <div className="gate">
      <form onSubmit={(e) => void submit(e)}>
        <h1>Sign in to Plumbline</h1>
        <label className="field">
          <span>Organization</span>
          <input name="org" required autoComplete="organization" defaultValue={org()} />
        </label>
        <label className="field">
          <span>Access token</span>
          <input name="token" type="password" required autoComplete="current-password" />
        </label>
        <RefusalText error={error} />
        <button type="submit" className="button primary">
          Sign in
        </button>
        <Link to="/help" className="small">
          Read the documentation
        </Link>
      </form>
    </div>
  );
}

function CommandMenu(p: { open: boolean; onClose: () => void }) {
  const go = useNavigate();
  const [text, setText] = useState("");
  const [at, setAt] = useState(0);
  useEffect(() => {
    setText("");
    setAt(0);
  }, [p.open]);
  const all = areas.map((a) => ({ name: `Go to ${a.name}`, run: () => void go(`/${a.path}`) }));
  const found = all.filter((c) => c.name.toLowerCase().includes(text.toLowerCase()));
  const run = (i: number) => {
    found[i]?.run();
    p.onClose();
  };
  return (
    <Dialog open={p.open} label="Command menu" onClose={p.onClose}>
      <div className="menu">
        <input
          autoFocus
          aria-label="Find a page or action"
          placeholder="Find a page or action"
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") setAt(Math.min(at + 1, found.length - 1));
            else if (e.key === "ArrowUp") setAt(Math.max(at - 1, 0));
            else if (e.key === "Enter") run(at);
            else return;
            e.preventDefault();
          }}
        />
        <ul role="listbox" aria-label="Results">
          {found.map((c, i) => (
            <li key={c.name}>
              <button type="button" role="option" aria-selected={i === at} onMouseEnter={() => setAt(i)} onClick={() => run(i)}>
                {c.name}
              </button>
            </li>
          ))}
          {found.length === 0 && <li className="notice">Nothing matches.</li>}
        </ul>
      </div>
    </Dialog>
  );
}

function SignedIn(p: { name: string }) {
  const live = useLive();
  const [menu, setMenu] = useState(false);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "k" && (e.metaKey || e.ctrlKey)) {
        e.preventDefault();
        setMenu((m) => !m);
      }
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
  return (
    <div className="shell">
      <aside className="side">
        <header>
          Plumbline <span className="muted small">{org()}</span>
        </header>
        <nav aria-label="Areas">
          {areas.map((a) => (
            <NavLink key={a.path} to={`/${a.path}`}>
              {a.name}
            </NavLink>
          ))}
        </nav>
        <footer>
          <button type="button" className="button quiet" onClick={() => setMenu(true)}>
            Find <kbd className="mono">Ctrl K</kbd>
          </button>
          <Calls />
          <Link to="/help" className="button quiet">
            Help
          </Link>
          <button type="button" className="button quiet wide" onClick={() => void signOut().then(() => location.reload())}>
            {p.name} <span>Sign out</span>
          </button>
        </footer>
      </aside>
      <main>
        {!live && (
          <p className="offline" role="status">
            Not connected. What you see may be out of date.
          </p>
        )}
        <Routes>
          {areas.map((a) => (
            <Route key={a.path} path={`/${a.path}/*`} element={<a.page />} />
          ))}
          <Route path="*" element={<Navigate to={`/${areas[0]?.path}`} replace />} />
        </Routes>
      </main>
      <CommandMenu open={menu} onClose={() => setMenu(false)} />
    </div>
  );
}

export function Shell() {
  const me = useRead("access.me", {}, org() !== "");
  if (me.data) return <SignedIn name={me.data.name} />;
  if (org() === "" || me.error?.refusal.code === "sign_in") return <SignIn />;
  return me.error ? <div className="gate">{me.error.message}</div> : null;
}
