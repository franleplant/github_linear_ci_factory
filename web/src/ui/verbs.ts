// The same action has the same name and the same key everywhere (NAV-1). The last part of an
// operation's name is its verb: `tickets.create` and `chat.create_channel` both create, so both
// answer to C and are called "New …". `web/check/text.ts` holds operation titles to this.
import type { OpName } from "../api/ops.gen";

export type Verb = keyof typeof verbs;
export const verbs = {
  create: { key: "c", starts: "New" },
  edit: { key: "e", starts: "Edit" },
  update: { key: "e", starts: "Edit" },
  comment: { key: "r", starts: "Comment" },
  reply: { key: "r", starts: "Reply" },
  assign: { key: "a", starts: "Assign" },
  claim: { key: "i", starts: "Claim" },
  release: { key: "u", starts: "Release" },
  clear: { key: "d", starts: "Clear" },
  finish: { key: "d", starts: "Finish" },
  approve: { key: "p", starts: "Approve" },
  rerun: { key: "x", starts: "Run again" },
  stop: { key: "s", starts: "Stop" },
  follow: { key: "f", starts: "Follow" },
  mute: { key: "m", starts: "Mute" },
} as const;

export function verbOf(op: OpName): Verb | undefined {
  const name = op.split(".")[1]?.split("_")[0] ?? "";
  return name in verbs ? (name as Verb) : undefined;
}
