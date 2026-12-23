import { Bell, BellOff, BellRing } from "lucide-react";
import { type Refused, useRead, useStart } from "../api/client";
import type { FollowChoice, FollowState } from "../api/ops.gen";
import { t } from "../text";
import { useCommand } from "./commands";
import { Menu } from "./menu";
import { Reference } from "./things";
import { toast } from "./toast";

const KINDS = ["ticket", "project", "document", "pull", "workflow", "repo"];
export const canFollow = (subject: string): boolean => KINDS.includes(subject.split(":")[0] ?? "");

/** What was chosen for something, in a word. */
export const followWord = (s: FollowState): string => (s.following === "on" ? t("Following") : s.following === "muted" ? t("Muted") : t("Follow"));

/** Chooses, says so, and lets it be taken back. */
export function useFollow(): (now: FollowState, choice: FollowChoice) => void {
  const start = useStart();
  const failed = (e: Refused) => toast({ text: e.refusal.message, problem: true });
  return (now, choice) => {
    const { subject } = now;
    const own = now.through === subject && now.following;
    const before: FollowChoice = own === "on" ? "follow" : own === "muted" ? "mute" : own === "off" ? "unfollow" : "automatic";
    const said: Record<FollowChoice, string> = {
      follow: t("You follow this now"),
      unfollow: t("You do not follow this any more"),
      mute: t("Muted. Only what is meant for you still reaches you"),
      automatic: t("This is chosen for you again"),
    };
    start("inbox.follow", { subject, choice }).then(
      () => toast({ text: said[choice], undo: () => void start("inbox.follow", { subject, choice: before }).catch(failed) }),
      failed,
    );
  };
}

/** The ways to choose for one thing, for a menu. */
export function useFollowChoices(state: FollowState | undefined) {
  const choose = useFollow();
  if (!state) return [];
  const own = state.through === state.subject;
  const now = state.following;
  const one = (choice: FollowChoice, name: string, note: string, chosen: boolean) => ({ name, note, chosen, run: () => choose(state, choice) });
  return [
    one("follow", t("Follow"), t("Hear everything"), now === "on"),
    one("mute", t("Mute"), t("Only what is meant for you"), now === "muted"),
    one("unfollow", t("Do not follow"), t("Even after taking part"), now === "off"),
    ...(own ? [one("automatic", t("Choose for me"), t("By what it is in and what you do"), false)] : []),
  ];
}

/** Whether you follow what is on the page, and a way to change it (NAV-11). F follows and M mutes. */
export function Follow(p: { subject: string }) {
  const { data } = useRead("inbox.follows", { subject: p.subject }, canFollow(p.subject));
  const choose = useFollow();
  const choices = useFollowChoices(data);
  const on = data?.following === "on";
  const muted = data?.following === "muted";
  const command = (choice: FollowChoice, name: string, keys: string) =>
    data ? { id: `follow:${keys}`, name, keys, request: { op: "inbox.follow" as const, input: { subject: p.subject, choice } }, run: () => choose(data, choice) } : null;
  useCommand(command(on ? "unfollow" : "follow", on ? t("Do not follow") : t("Follow"), "f"));
  useCommand(command(muted ? "automatic" : "mute", muted ? t("Unmute") : t("Mute"), "m"));
  if (!data) return null;
  const elsewhere = data.through && data.through !== p.subject;
  const Icon = on ? BellRing : muted ? BellOff : Bell;
  return (
    <span className="follow">
      <Menu
        label={t("What you hear of this")}
        className="inline-choice"
        button={
          <>
            <Icon aria-hidden="true" />
            {followWord(data)}
          </>
        }
        choices={choices}
      />
      {elsewhere && data.following && (
        <span className="muted small">
          {t("through")} <Reference subject={(data.through ?? "").split("#")[0] ?? ""} plain />
        </span>
      )}
    </span>
  );
}
