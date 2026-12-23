import type { Ops } from "../../api/ops.gen";

export type { Ops, Ticket } from "../../api/ops.gen";
/** The server always sends every part. They are optional only when changing them. */
export type Flow = Required<Ops["teams.workflow"]["output"]>;
export type Detail = Ops["tickets.get"]["output"];
