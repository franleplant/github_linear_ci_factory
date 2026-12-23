// What a browser does for passkeys, around the steps that the server decides on.
import { Refused, auth } from "../api/client";
import { t } from "../text";

function toBytes(text: string): Uint8Array<ArrayBuffer> {
  const plain = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
  return Uint8Array.from(plain, (c) => c.charCodeAt(0));
}
function toText(bytes: ArrayBuffer): string {
  const plain = String.fromCharCode(...new Uint8Array(bytes));
  return btoa(plain).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

/** Asks the browser, and says in words what went wrong there. */
async function browser<T>(ask: () => Promise<Credential | null>): Promise<T> {
  if (!("PublicKeyCredential" in window)) throw new Refused({ code: "conflict", message: t("This browser cannot use passkeys. Use a password instead.") });
  try {
    const made = await ask();
    if (made) return made as T;
  } catch (e) {
    if ((e as Error).name === "InvalidStateError") throw new Refused({ code: "conflict", message: t("This device already has a passkey for your account.") });
  }
  throw new Refused({ code: "conflict", message: t("No passkey was used. Try again, or choose another way.") });
}

/** Makes a passkey for whoever these steps are about. `person` is what the browser shows beside it. */
export async function makePasskey(person: { address: string; name: string; isNew: boolean }): Promise<string | undefined> {
  const asked = await auth("passkey", { new: true });
  const made = await browser<PublicKeyCredential>(() =>
    navigator.credentials.create({
      publicKey: {
        challenge: toBytes(asked.challenge),
        rp: { id: asked.site, name: "Plumbline" },
        user: { id: toBytes(asked.user), name: person.address, displayName: person.name },
        pubKeyCredParams: [-7, -8, -257].map((alg) => ({ type: "public-key", alg })),
        authenticatorSelection: { residentKey: "required", userVerification: "required" },
        attestation: "none",
      },
    }),
  );
  const response = made.response as AuthenticatorAttestationResponse;
  const done = await auth("passkey/add", {
    ...(person.isNew ? { name: person.name } : {}),
    passkey: deviceName(navigator.userAgent),
    client: toText(response.clientDataJSON),
    attestation: toText(response.attestationObject),
  });
  return done.recovery_code;
}

/** Signs in, or shows that it is still the same person. */
export async function givePasskey(): Promise<void> {
  const asked = await auth("passkey", {});
  const got = await browser<PublicKeyCredential>(() =>
    navigator.credentials.get({ publicKey: { challenge: toBytes(asked.challenge), rpId: asked.site, userVerification: "required" } }),
  );
  const response = got.response as AuthenticatorAssertionResponse;
  await auth("passkey/check", {
    id: got.id,
    client: toText(response.clientDataJSON),
    authenticator: toText(response.authenticatorData),
    signature: toText(response.signature),
  });
}

const browsers: [RegExp, string][] = [
  [/Edg(e|A|iOS)?\//, "Edge"],
  [/OPR\//, "Opera"],
  [/(Firefox|FxiOS)\//, "Firefox"],
  [/(Chrome|CriOS|HeadlessChrome)\//, "Chrome"],
  [/Safari\//, "Safari"],
];
const systems: [RegExp, string][] = [
  [/iPhone/, "iPhone"],
  [/iPad/, "iPad"],
  [/Android/, "Android"],
  [/Windows/, "Windows"],
  [/Mac OS X/, "macOS"],
  [/CrOS/, "ChromeOS"],
  [/Linux/, "Linux"],
];
/** What a person would call a browser, from what it says about itself. */
export function deviceName(agent: string): string {
  const of = (all: [RegExp, string][]) => all.find(([is]) => is.test(agent))?.[1];
  const [browser, system] = [of(browsers), of(systems)];
  if (browser && system) return t("{browser} on {system}", { browser, system });
  return browser ?? system ?? agent.slice(0, 60);
}
