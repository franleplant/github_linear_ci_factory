// Shows alerts while Plumbline is closed (NAV-17). The browser starts this by itself when one
// arrives, so it has nothing of the app: `crates/server/src/push.rs` sends all that is shown. Like
// the app, it changes things only by an operation, as whoever is signed in here.

// A test is about nothing but the inbox itself.
const page = (alert) => (alert.about.startsWith("inbox:") ? "/inbox" : `/at/${alert.about}`);
const open = (alert) => `/${alert.org}${page(alert)}`;
const show = (title, options) => self.registration.showNotification(title, { icon: "/icon-192.png", badge: "/badge.png", ...options });

self.addEventListener("push", (event) => {
  const alert = event.data?.json();
  if (!alert) return;
  const { org, about, title, what, answers } = alert;
  // One thing has one alert. What is new about it takes the place of what was there.
  const options = { body: what, tag: `${org} ${about}`, renotify: true, data: alert };
  options.actions = answers.map((a, i) => ({ action: String(i), title: a.label }));
  event.waitUntil(show(title, options));
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const alert = event.notification.data;
  const answer = alert.answers[Number(event.action || "-1")];
  event.waitUntil(answer ? give(alert, answer) : look(alert));
});

async function give(alert, answer) {
  const tag = `${alert.org} ${alert.about}`;
  let refused = "Plumbline cannot be reached. Open this to try again.";
  try {
    const response = await fetch(`/api/v1/${alert.org}/${answer.op}`, {
      method: "POST",
      // Pressing it twice answers once.
      headers: { "content-type": "application/json", "idempotency-key": `${tag} ${answer.label}`.replace(/[^\w:-]/g, "-").slice(0, 100) },
      body: JSON.stringify(answer.input),
    });
    if (response.ok) return show(alert.title, { body: `You answered: ${answer.label}`, tag, silent: true, data: { ...alert, answers: [] } });
    refused = (await response.json()).message ?? refused;
  } catch {
    // It is said below.
  }
  // Someone else was first, they are signed out, or it needs them to show who they are.
  return show(alert.title, { body: `Not answered. ${refused}`, tag, data: { ...alert, answers: [] } });
}

/** In a page that is open already, if there is one. */
async function look(alert) {
  const pages = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
  const there = pages.find((p) => new URL(p.url).pathname.startsWith(`/${alert.org}/`));
  if (!there) return self.clients.openWindow(open(alert));
  await there.focus();
  there.postMessage({ open: page(alert) });
}
