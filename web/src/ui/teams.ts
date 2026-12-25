// In what order teams are offered.
import type { LevelName } from "../api/ops.gen";

/** The teams someone writes in come before those they only read. */
export const yoursFirst = <T extends { access: LevelName }>(teams: T[]): T[] => [...teams.filter((x) => x.access !== "read"), ...teams.filter((x) => x.access === "read")];
