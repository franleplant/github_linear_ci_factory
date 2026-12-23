// Keeps what someone types in step with the server and with everyone else who writes in the same
// document (PLAN-11, G12).
import type { ChangeSet } from "@codemirror/state";
import { Refused, call } from "../../api/client";
import type { DocEdit } from "../../api/ops.gen";
import { Copy } from "./copy";

export type Saving = { state: "saved" | "saving" | "offline" } | { state: "refused"; error: Refused };

/** Between two edits that are sent, so that words travel together. */
const GAP = 250;
/** After these the server has said no. After anything else nobody knows, so it is asked again. */
const final = ["not_found", "forbidden", "invalid", "conflict", "sign_in", "needs_person", "key_reused"];
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export class Session {
  readonly copy: Copy;
  private readonly document: string;
  private busy = false;
  private known: number;
  /** What to do with an edit by someone else, and with news about saving. Not set once the page is gone. */
  onEdit: ((changes: ChangeSet, edit: DocEdit) => void) | undefined;
  onSaving: ((saving: Saving) => void) | undefined;

  constructor(document: string, version: number, text: string) {
    this.document = document;
    this.copy = new Copy(version, text);
    this.known = version;
  }
  type(changes: ChangeSet): void {
    this.copy.type(changes);
    this.onSaving?.({ state: "saving" });
    void this.run();
  }
  /** The server is at this version now. */
  heard(version: number): void {
    this.known = Math.max(this.known, version);
    void this.run();
  }
  /** One thing after another until both sides have everything. Goes on after the page is closed. */
  private async run(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      while (this.copy.waits || this.known > this.copy.version) {
        if (this.known > this.copy.version) await this.takeIn();
        if (!this.copy.waits) continue;
        await wait(GAP);
        await this.send();
      }
      this.onSaving?.({ state: "saved" });
    } catch (e) {
      if (!(e instanceof Refused)) throw e;
      this.onSaving?.({ state: "refused", error: e });
    } finally {
      this.busy = false;
    }
  }
  private async send(): Promise<void> {
    const edit = this.copy.take();
    if (!edit) return;
    if (edit.puts.length === 0) return this.copy.landed(edit.version);
    const key = crypto.randomUUID();
    try {
      const { version } = await this.until(() => call("documents.type", { document: this.document, ...edit }, { key }));
      this.copy.landed(version);
    } catch (e) {
      this.copy.refused();
      if (!(e instanceof Refused) || e.refusal.code !== "stale") throw e;
      await this.takeIn();
    }
  }
  private async takeIn(): Promise<void> {
    do {
      const { edits, version } = await this.until(() => call("documents.since", { document: this.document, version: this.copy.version }));
      this.known = version;
      for (const e of edits) {
        const changes = this.copy.receive(e.puts);
        this.onEdit?.(changes, e);
      }
    } while (this.known > this.copy.version);
  }
  /** Asks again until there is an answer. The repeat key makes sure that an edit is made once. */
  private async until<T>(ask: () => Promise<T>): Promise<T> {
    for (let n = 0; ; n++) {
      try {
        const answer = await ask();
        if (n > 0) this.onSaving?.({ state: "saving" });
        return answer;
      } catch (e) {
        if (!(e instanceof Refused) || e.refusal.code === "stale" || final.includes(e.refusal.code)) throw e;
        this.onSaving?.({ state: "offline" });
        await wait(Math.min(5000, 300 * 2 ** n));
      }
    }
  }
}
