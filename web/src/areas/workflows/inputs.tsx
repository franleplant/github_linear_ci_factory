// What a workflow asks for when it is started by hand.
import type { WorkflowInput } from "../../api/ops.gen";
import { CheckField, SelectField, TextField } from "../../ui";

export function InputField(p: { input: WorkflowInput; autoFocus?: boolean }) {
  const { name, about, kind = "text", options = [], default: usual } = p.input;
  const shared = { autoFocus: p.autoFocus ?? false, name: `in:${name}`, label: <bdi>{name}</bdi>, ...(about ? { hint: <bdi>{about}</bdi> } : {}) };
  if (kind === "yes_no") return <CheckField {...shared} defaultChecked={usual === true} />;
  if (kind === "choice") return <SelectField {...shared} options={options.map((o) => ({ value: o, name: o }))} {...(typeof usual === "string" ? { defaultValue: usual } : {})} />;
  return <TextField {...shared} type={kind === "number" ? "number" : "text"} required={usual === undefined || usual === null} {...(usual === undefined || usual === null ? {} : { defaultValue: String(usual) })} />;
}

/** What was filled in, each as the kind of value that was asked for. */
export function inputsOf(inputs: WorkflowInput[], form: FormData): Record<string, never> {
  const given: Record<string, unknown> = {};
  for (const { name, kind } of inputs) {
    const v = form.get(`in:${name}`);
    if (kind === "yes_no") given[name] = v !== null;
    else if (v !== null && v !== "") given[name] = kind === "number" ? Number(v) : v;
  }
  return given as Record<string, never>;
}
