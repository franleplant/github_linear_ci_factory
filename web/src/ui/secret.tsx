// Secrets made in the browser. The server only ever gets their hash, and they are shown once.
import { Check, Copy } from "lucide-react";
import { useEffect, useState } from "react";
import { t } from "../text";

const hex = (bytes: Uint8Array): string => [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
export async function sha256(text: string): Promise<string> {
  return hex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text))));
}

/** 32 random bytes, for a program to keep. */
export const longSecret = (): string => hex(crypto.getRandomValues(new Uint8Array(32)));
const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
/** 100 random bits that a person can write down: `ABCDE-FGHIJ-KLMNO-PQRST`. */
export function writtenSecret(): string {
  const all = [...crypto.getRandomValues(new Uint8Array(20))].map((b) => LETTERS[b % 32]).join("");
  return all.match(/.{5}/g)?.join("-") ?? "";
}

/** A new secret and its hash, and how to get another once this one has been used. */
export function useSecret(make: () => string, plain: (secret: string) => string = (s) => s): { secret: string; hash: string; next: () => void } {
  const [secret, setSecret] = useState(make);
  const [hash, setHash] = useState("");
  const kept = plain(secret);
  useEffect(() => {
    void sha256(kept).then(setHash);
  }, [kept]);
  return { secret, hash, next: () => setSecret(make()) };
}

/** Something to copy, such as a secret, a link or a setting for another program. */
export function Copyable(p: { label: string; value: string; /** Written out, as a secret is shown only once. */ tell?: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="field">
      <span className="label">{p.label}</span>
      {p.tell && <p className="hint">{p.tell}</p>}
      <div className="copyable">
        <code dir="ltr">{p.value}</code>
        <button
          type="button"
          className="button"
          onClick={() => {
            void navigator.clipboard.writeText(p.value).then(() => {
              setCopied(true);
              setTimeout(() => setCopied(false), 1500);
            });
          }}
        >
          {copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
          {copied ? t("Copied") : t("Copy")}
          <span className="unseen">{p.label}</span>
        </button>
      </div>
    </div>
  );
}
