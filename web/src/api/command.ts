// The same request for an agent, a terminal, or a program (MCP-4). `scripts/check.sh web` compares
// the commands with the ones the command line program itself writes, for every operation.

/** How a field is written on the command line. Matches `Kind` in `crates/cli/src/command.rs`. */
export type Kind = "text" | "flag" | "json" | "texts";

const quote = (text: string) => (/^[\w\-./:@%+=,]+$/.test(text) ? text : `'${text.replaceAll("'", "'\\''")}'`);

export function asCommand(op: string, fields: Record<string, Kind>, input: object): string {
  const words = op.replace(".", " ").replaceAll("_", "-").split(" ");
  const odd: Record<string, unknown> = {};
  for (const [field, value] of Object.entries(input)) {
    const option = `--${field.replaceAll("_", "-")}`;
    const say = (text: string) => (text.startsWith("--") ? words.push(`${option}=${text}`) : words.push(option, text));
    const kind = fields[field];
    if (value === null || value === undefined) continue;
    // A dash by itself would be read as standard input.
    const dash = (kind === "text" && value === "-") || (kind === "texts" && Array.isArray(value) && value.includes("-"));
    if (dash) odd[field] = value;
    else if (kind === "text" && typeof value === "string") say(value);
    else if (kind === "texts" && Array.isArray(value) && value.length > 0) value.forEach((v) => say(String(v)));
    else if (kind === "flag") words.push(value ? option : `${option}=false`);
    else if (kind === "json") say(JSON.stringify(value));
    else odd[field] = value;
  }
  // An operation with a field called `input` has that behind the usual name.
  if (Object.keys(odd).length > 0) words.push("input" in fields ? "--fields" : "--input", JSON.stringify(odd));
  return `plumbline ${words.map(quote).join(" ")}`;
}

export function asMcp(op: string, input: object): string {
  const params = { name: op.replaceAll(".", "_"), arguments: input };
  return JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params }, null, 2);
}

export function asHttp(op: string, org: string, input: object): string {
  const lines = [`POST /api/v1/${org}/${op}`, "Authorization: Bearer YOUR_TOKEN", "Content-Type: application/json"];
  return `${lines.join("\n")}\n\n${JSON.stringify(input, null, 2)}`;
}
