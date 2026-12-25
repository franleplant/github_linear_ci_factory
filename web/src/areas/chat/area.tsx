import { Hash, MessageSquare, Vote } from "lucide-react";
import { lazy } from "react";
import { call, callAll } from "../../api/client";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { DecisionState } from "./DecisionState";
import { excerpt } from "./parts";

export const chat: Area = {
  path: "chat",
  name: t("Chat"),
  icon: MessageSquare,
  key: "k",
  also: t("messages channels talk slack"),
  starts: [
    { name: t("New direct message"), also: t("write send message dm chat talk to someone"), to: "/chat", command: "chat:direct" },
    { name: t("Find a channel"), also: t("join all channels browse"), to: "/chat/browse" },
  ],
  page: screen(() => import("./Chat").then((m) => m.Chat)),
  discussion: lazy(() => import("./Conversation").then((m) => ({ default: m.Discussion }))),
  asked: lazy(() => import("./Asked").then((m) => ({ default: m.AskedAbout }))),
  // The same as in `crates/app/src/objects.rs`, which says who can read each.
  discusses: ["ticket", "run", "proposal", "template", "project", "initiative", "cycle", "approval", "topic", "vulnerability", "advisory"],
  kinds: [
    {
      kind: "channel",
      name: t("Channel"),
      icon: Hash,
      to: (id) => `/chat/c/${id}`,
      look: async (id) => ({ title: (await call("chat.channel", { channel: id })).name }),
      find: async (text) => {
        const items = await callAll("chat.channels", {});
        const { direct } = await call("chat.overview", {});
        const all = [...items.map((c) => ({ id: c.id, title: c.name })), ...direct.map((d) => ({ id: d.channel.id, title: d.name }))];
        return all
          .filter((c) => c.title.toLowerCase().includes(text.toLowerCase().replace("#", "")))
          .slice(0, 6)
          .map((c) => ({ subject: `channel:${c.id}`, title: c.title }));
      },
    },
    {
      kind: "message",
      name: t("Message"),
      icon: MessageSquare,
      to: (id) => `/chat/m/${id}`,
      look: async (id) => {
        const { message } = await call("chat.get", { message: id });
        return { title: `${message.author.name}: ${excerpt(message.text) || t("a message")}` };
      },
      find: async (text) =>
        (await call("chat.search", { text })).items.slice(0, 5).map((f) => ({ subject: `message:${f.message.id}`, title: `${f.message.author.name}: ${excerpt(f.message.text)}` })),
    },
    {
      kind: "decision",
      brief: lazy(() => import("./Decision").then((m) => ({ default: m.DecisionInShort }))),
      name: t("Decision"),
      icon: Vote,
      to: (id) => `/chat/d/${id}`,
      look: async (id) => {
        const { decision } = await call("decisions.get", { decision: id });
        return { title: decision.question, status: <DecisionState decision={decision} /> };
      },
    },
  ],
  connected: async (subject) => {
    const [linked, about] = await Promise.all([call("chat.linked", { object: subject }), call("decisions.list", { about: subject })]);
    const seen = new Set<string>();
    return [
      ...about.items.map((d) => ({ how: t("Decisions"), subject: `decision:${d.decision.id}` })),
      ...linked.items
        .filter((f) => !f.message.decision && !f.message.shows && !seen.has(f.message.id) && seen.add(f.message.id))
        .slice(0, 5)
        .map((f) => ({ how: f.message.became?.includes(subject) ? t("Made from") : t("Mentioned in"), subject: `message:${f.message.id}` })),
    ];
  },
};
