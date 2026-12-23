// Giving a repository to another organization, and taking one over.
import { ArrowRightLeft, PackageOpen } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useLocation } from "react-router";
import { org, useRead } from "../../api/client";
import type { MovedTo, RepoView } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Act, Copyable, Dialog, FormButton, Notice, Page, StatusMark, TextField, Time, longSecret, useNames, useSecret } from "../../ui";
import * as links from "./links";

export function Transfer(p: { repo: RepoView }) {
  const { repo } = p;
  const { secret, hash, next } = useSecret(longSecret);
  const [shown, setShown] = useState("");
  const offer = useRead("code.offered_transfer", { repo: repo.id });
  const name = useNames();
  return (
    <section>
      <header>
        <h2>{t("Another organization")}</h2>
        <span className="actions">
          {offer.data && <Act op="code.cancel_transfer" input={{ repo: repo.id }} label={t("Cancel")} done={t("The code does not work any more.")} />}
          <FormButton
            op="code.offer_transfer"
            label={offer.data ? t("Make another code") : t("Transfer")}
            submit={t("Make the code")}
            icon={<ArrowRightLeft aria-hidden="true" />}
            lasting={t("Nothing changes until someone uses the code. After that, only they can give it back.")}
            input={(form) => ({ repo: repo.id, hash, confirm: String(form.get("confirm")) })}
            onDone={() => {
              setShown(`${org()}.${secret}`);
              next();
            }}
          >
            <p>{t("You get a code to give to someone in the other organization. When they use it, the repository is theirs, with its code, branches, releases and rules. Old addresses lead there.")}</p>
            <p>{t("Pull requests and tickets stay here. Open pull requests are closed.")}</p>
            <TextField name="confirm" label={t("Name of the repository")} hint={t("Type {name} to confirm.", { name: repo.name })} required autoFocus />
          </FormButton>
        </span>
      </header>
      {offer.data ? (
        <p>
          <StatusMark mark="half">{t("Waiting for someone to use the code")}</StatusMark>{" "}
          <span className="muted small">{rich("Made by {name}. It works until {time}.", { name: <bdi>{name(offer.data.by)}</bdi>, time: <Time at={offer.data.until} /> })}</span>
        </p>
      ) : (
        <p className="muted">{t("Someone there takes the repository over with a code that you make here.")}</p>
      )}
      <Dialog open={shown !== ""} label={t("Code for taking over {name}", { name: repo.name })} onClose={() => setShown("")} alert>
        <div className="dialog-body">
          <p>{t("Copy it now. It works once, within 7 days, for anyone who has it. Nobody can show it to you again.")}</p>
          <Copyable label={t("Code")} value={shown} />
        </div>
      </Dialog>
    </section>
  );
}

export function TakeOver() {
  return (
    <FormButton
      op="code.take_over"
      icon={<PackageOpen aria-hidden="true" />}
      label={t("Take over")}
      input={(form) => ({ code: String(form.get("code")).trim(), name: String(form.get("name")).trim() })}
    >
      <p>{t("Someone who manages a repository in another organization can make a code for giving it to you. Only you and those you invite will see it here.")}</p>
      <TextField name="code" label={t("Code")} required autoFocus mono autoComplete="off" />
      <TextField name="name" label={t("Name")} hint={t("What it is called here.")} required maxLength={100} />
    </FormButton>
  );
}

/** What was taken over and is not here yet, or never will be. */
export function OnTheirWay() {
  const all = useRead("code.arrivals", {}).data ?? [];
  const day = Date.now() - 86_400_000;
  const open = all.filter((a) => a.state === "on_its_way" || (a.state === "refused" && a.at > day));
  if (open.length === 0) return null;
  return (
    <ul className="arrivals" aria-label={t("Repositories on their way")}>
      {open.map((a) => (
        <li key={a.repo}>
          {a.state === "refused" ? <StatusMark mark="failed" tone="bad">{t("Could not be taken over")}</StatusMark> : <StatusMark mark="half">{t("On its way")}</StatusMark>} <bdi>{a.name}</bdi>{" "}
          <span className="muted small">
            {t("from {organization}", { organization: a.from })}
            {a.state === "refused" && <>. {t("The code was wrong, older than 7 days, or used before. Ask for a new one.")}</>}
          </span>
        </li>
      ))}
    </ul>
  );
}

/** In the place of a repository that another organization has now. Leads members of that one on. */
export function Gone(p: { repo: RepoView; to: MovedTo }) {
  const { to, repo } = p;
  const { pathname, search, hash } = useLocation();
  const rest = pathname.split("/").slice(3).join("/");
  const there = `/${encodeURIComponent(to.org)}${links.home(to.name)}${rest ? `/${rest}` : ""}${search}${hash}`;
  const mine = useRead("account.organizations", {});
  const inside = mine.data?.organizations.some((o) => o.org === to.org) ?? false;
  useEffect(() => {
    if (inside) location.replace(there);
  }, [inside, there]);
  return (
    <Page title={repo.name} crumbs={[{ name: t("Code"), to: "/code" }]}>
      <Notice title={t("{name} is in another organization now", { name: repo.name })} icon={ArrowRightLeft}>
        <p>{t("It is called {name} in {organization}. You need access there to open it. Pull requests from before are still here.", { name: to.name, organization: to.org })}</p>
        <p>
          <a className="button primary" href={there}>
            {t("Go there")}
          </a>{" "}
          <Link className="button" to="/code">
            {t("All repositories")}
          </Link>
        </p>
      </Notice>
    </Page>
  );
}
