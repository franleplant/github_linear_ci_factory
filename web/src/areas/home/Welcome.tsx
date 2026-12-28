// For someone on their first visit: who works in their team, and whom to ask about its agents.
import { useRead } from "../../api/client";
import { plural, rich } from "../../text";
import { Reference, Who, useMembers } from "../../ui";

export function Welcome(p: { team: string }) {
  const inside = useRead("access.team", { team: p.team }).data?.members;
  const me = useRead("access.me", {}).data?.id;
  const members = useMembers();
  const team = <Reference key="team" subject={`team:${p.team}`} plain />;
  if (!inside || members.size === 0) return <p className="home-welcome">{rich("You are in the team {team}.", { team })}</p>;
  const all = inside.flatMap((id) => members.get(id) ?? []).filter((m) => m.active && m.id !== me);
  const agents = all.filter((m) => m.kind === "agent");
  const people = plural(all.length - agents.length, { one: "{n} other person", other: "{n} other people" });
  const by = [...new Set(agents.flatMap((a) => (a.sponsor && "member" in a.sponsor ? [a.sponsor.member] : [])))].filter((id) => id !== me);
  const who = by.map((id) => <Who key={id} id={id} />);
  // With more of them, the page of each agent says it.
  const FEW = 3;
  if (agents.length === 0) return <p className="home-welcome">{rich("You are in the team {team}, with {people}.", { team, people })}</p>;
  return (
    <p className="home-welcome">
      {rich("You are in the team {team}, with {people} and {agents}.", { team, people, agents: plural(agents.length, { one: "{n} agent", other: "{n} agents" }) })}{" "}
      {by.length === 1 && rich("{who} answers for what the agents do.", { who })}
      {by.length > 1 && by.length <= FEW && rich("{who} answer for what the agents do.", { who })}
    </p>
  );
}
