// Apart from the page of one's own agent, because the box to ask or tell is there from the start.
import { useNavigate } from "react-router";
import { useAct, useRead } from "../../api/client";
import { useMembers } from "../../ui";

/** Writes to one's own agent from elsewhere, such as the box, and goes to that conversation. */
export function useSaying() {
  const mine = useRead("assistant.show", {}).data?.yours;
  const name = useMembers().get(mine?.agent ?? "")?.name;
  const act = useAct("chat.post");
  const go = useNavigate();
  const say = (text: string, then: () => void) => {
    if (!mine || act.isPending) return;
    const onSuccess = () => {
      then();
      void go(`/chat/c/${mine.conversation.slice("channel:".length)}`);
    };
    act.mutate({ conversation: mine.conversation, text }, { onSuccess });
  };
  return { to: mine ? (name ?? "") : "", say, error: act.error };
}
