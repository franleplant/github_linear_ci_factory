// Why a goal stands as it does, for whoever reads about it elsewhere, such as on Now.
import { useRead } from "../../api/client";
import { HowItStands, isOver } from "./state";

export function ProjectInShort(p: { id: string }) {
  const { data } = useRead("projects.get", { project: p.id });
  return data ? <HowItStands now={data.now} over={isOver(data.project)} /> : null;
}
