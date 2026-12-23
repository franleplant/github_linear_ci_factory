import { Users } from "lucide-react";
import { t } from "../../text";
import type { Area } from "../../ui";
import { Members } from "./Members";

export const members: Area = { path: "members", name: t("Members"), icon: Users, key: "m", page: Members };
