import { createDecipheriv, createECDH, hkdfSync, randomBytes } from "node:crypto";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

/** What a service worker has, as far as this script needs it. */
type Shown = { title: string; body: string; actions: { title: string }[] };
type Worker = EventTarget & { shown: number; registration: { getNotifications: () => Promise<Shown[]>; showNotification: (...what: unknown[]) => Promise<void> } };

/** Opens what was sealed for the browser (RFC 8291). */
function opened(own: ReturnType<typeof createECDH>, secret: Buffer, body: Buffer): string {
  const [salt, theirs, sealed] = [body.subarray(0, 16), body.subarray(21, 86), body.subarray(86)];
  const info = Buffer.concat([Buffer.from("WebPush: info\0"), own.getPublicKey(), theirs]);
  const first = Buffer.from(hkdfSync("sha256", own.computeSecret(theirs), secret, info, 32));
  const part = (name: string, long: number) => Buffer.from(hkdfSync("sha256", first, salt, `Content-Encoding: ${name}\0`, long));
  const d = createDecipheriv("aes-128-gcm", part("aes128gcm", 16), part("nonce", 12));
  d.setAuthTag(sealed.subarray(-16));
  return Buffer.concat([d.update(sealed.subarray(0, -16)), d.final()]).subarray(0, -1).toString();
}

test("someone is alerted while Plumbline is closed, and answers from the alert", { tag: "@film" }, async ({ page, request, context }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  await boss.use("access_create_team", { name: "Ferries", handle: "ferries", visibility: "organization" }).catch(() => undefined);
  const agent = await Agent.join(request, "Pilot", "ferries");
  const ways = { app: true, browser: true, email: false, summary: false };
  await boss.use("inbox_choose", { routes: [{ kind: "decision", source: "agent", routes: ways }] });

  // The service that a browser's company runs. No test can reach a real one.
  const own = createECDH("prime256v1");
  own.generateKeys();
  const secret = randomBytes(16);
  const arrived: string[] = [];
  const service = createServer((q, a) => {
    const parts: Buffer[] = [];
    q.on("data", (b: Buffer) => parts.push(b)).on("end", () => {
      arrived.push(opened(own, secret, Buffer.concat(parts)));
      a.writeHead(201).end();
    });
  });
  await new Promise<void>((done) => service.listen(0, "localhost", done));
  const address = `http://localhost:${(service.address() as AddressInfo).port}/send/sam`;
  await context.grantPermissions(["notifications"]);
  await context.addInitScript(
    ([at, key, auth]) => {
      let made: unknown = null;
      const bytes = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0)).buffer;
      PushManager.prototype.getSubscription = async () => made as PushSubscription;
      PushManager.prototype.subscribe = async (o) => {
        const options = { applicationServerKey: (o?.applicationServerKey as Uint8Array).buffer };
        made = { endpoint: at, options, getKey: (name: string) => bytes(name === "auth" ? auth : key), unsubscribe: async () => true };
        return made as PushSubscription;
      };
    },
    [address, own.getPublicKey("base64"), secret.toString("base64")] as const,
  );

  await signIn(page);
  await open(page, "inbox/settings");
  await say(page, "Sam wants to know of decisions, also while Plumbline is closed.");
  await page.getByRole("checkbox", { name: /^Show what it is about/ }).check();
  await page.getByRole("button", { name: "Alert me on this device" }).click();
  await expect(page.getByRole("list", { name: "Browsers that alert you" })).toContainText("This one");
  // It ends with an alert to see that it works.
  await expect.poll(() => arrived.length).toBe(1);
  expect(JSON.parse(arrived.shift()!)).toMatchObject({ title: "Plumbline", what: "Alerts from Plumbline arrive here." });
  await look(page);

  const worker = context.serviceWorkers()[0] ?? (await context.waitForEvent("serviceworker"));
  // Chromium drops an alert if it is asked for its alerts while it is still putting that one up.
  await worker.evaluate(() => {
    const here = self as unknown as Worker;
    const show = here.registration.showNotification.bind(here.registration);
    here.shown = 0;
    here.registration.showNotification = (...what) => show(...what).then(() => void here.shown++);
  });
  const shown = (n: number) => expect.poll(() => worker.evaluate(() => (self as unknown as Worker).shown)).toBe(n);
  const cdp = await context.newCDPSession(page);
  const found = new Promise<string>((done) => cdp.on("ServiceWorker.workerRegistrationUpdated", (e) => e.registrations[0] && done(e.registrations[0].registrationId)));
  await cdp.send("ServiceWorker.enable");
  const registrationId = await found;

  const t = await agent.use("tickets_create", { team: "ferries", title: "Watch the fog" });
  const d = await agent.use("decisions_ask", {
    conversation: `ticket:${t.id}`,
    question: "May the ferry leave before the fog lifts?",
    options: [{ label: "Wait for it" }, { label: "Leave now" }],
    ask: [me],
  });
  await expect.poll(() => arrived.length).toBe(1);
  // One that has only just been installed gets nothing yet.
  await page.evaluate(() => navigator.serviceWorker.ready.then((r) => new Promise<void>((done) => (r.active?.state === "activated" ? done() : r.active?.addEventListener("statechange", () => done())))));
  await cdp.send("ServiceWorker.deliverPushMessage", { origin: new URL(page.url()).origin, registrationId, data: arrived[0]! });
  const alerts = () =>
    worker.evaluate(async () => {
      const all = await (self as unknown as Worker).registration.getNotifications();
      return all.map((n) => ({ title: n.title, body: n.body, actions: n.actions.map((a) => a.title) }));
    });
  await shown(1);
  expect(await alerts()).toEqual([{ title: "May the ferry leave before the fog lifts?", body: expect.any(String) as unknown as string, actions: ["Wait for it", "Leave now"] }]);

  await worker.evaluate(async () => {
    const here = self as unknown as Worker;
    const [notification] = await here.registration.getNotifications();
    const Pressed = (self as unknown as { NotificationEvent: new (kind: string, what: object) => Event }).NotificationEvent;
    here.dispatchEvent(new Pressed("notificationclick", { notification, action: "0" }));
  });
  await expect.poll(async () => (await boss.use("decisions_get", { decision: d.id })).decision.chosen).toBe(0);
  await shown(2);
  expect((await alerts())[0]?.body).toBe("You answered: Wait for it");

  await page.getByRole("button", { name: /Stop alerts/ }).click();
  await expect(page.getByRole("button", { name: "Alert me on this device" })).toBeVisible();
  service.close();
});
