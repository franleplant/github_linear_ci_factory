// Writing to someone, from wherever they are (CHAT-17).
import { MessageSquare } from "lucide-react";
import { useNavigate } from "react-router";
import { t } from "../text";
import { Act } from "./act";

/** Opens the direct conversation with a person or an agent. */
export function MessageButton(p: { to: string; name: string }) {
  const go = useNavigate();
  return <Act op="chat.open_direct" input={{ members: [p.to] }} label={t("Message")} of={p.name} icon={MessageSquare} keys="m" onDone={(c) => void go(`/chat/c/${c.id}`)} />;
}
