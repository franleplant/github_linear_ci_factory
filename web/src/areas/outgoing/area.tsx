import { Send } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import type { Area } from "../../ui";
import { Outgoing } from "./Outgoing";
import { AddressState } from "./state";

export const outgoing: Area = {
  path: "outgoing",
  name: t("Outgoing web requests"),
  icon: Send,
  key: "o",
  page: Outgoing,
  kinds: [
    {
      kind: "outgoing_address",
      name: t("Outgoing address"),
      icon: Send,
      to: (id) => `/outgoing/${id}`,
      look: async (id) => {
        const address = await call("outgoing.address", { address: id });
        return { title: address.name, status: <AddressState address={address} /> };
      },
    },
  ],
};
