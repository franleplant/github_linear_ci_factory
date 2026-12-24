// The server refuses a field that an operation does not take. TypeScript lets one through that comes
// from a variable or with `...`, so this asks it what every input holds, at any depth.
//
//   node web/check/fields.ts          Lists what an input has too much.
import { existsSync } from "node:fs";
import { join, relative } from "node:path";
import { type Expression, type Node, SyntaxKind, isExpression } from "typescript/ast";
import { API, type Checker, type Program, type Type, TypeFlags } from "typescript/sync";

const nothing = TypeFlags.Undefined | TypeFlags.Null | TypeFlags.Never;
const objects = TypeFlags.Object | TypeFlags.Intersection;

class Inputs {
  private readonly seen = new Set<string>();
  private readonly checker: Checker;
  private readonly inputs: Set<number>;
  constructor(checker: Checker, inputs: Set<number>) {
    this.checker = checker;
    this.inputs = inputs;
  }

  /** The parts of a type that say something: the members of a union, and not `undefined`. */
  private parts(type: Type): Type[] {
    const all = type.isUnionType() ? type.getTypes() : [type];
    return all.filter((t) => !(t.flags & nothing));
  }
  takes(type: Type): Type[] {
    return this.parts(type).filter((t) => this.inputs.has(t.id));
  }
  /** The first field that is given and not taken. */
  extra(given: Type, taken: Type[], at = ""): string | undefined {
    const forms = taken.flatMap((t) => this.parts(t)).filter((t) => t.flags & objects);
    if (!forms.length || taken.some((t) => t.flags & (TypeFlags.Any | TypeFlags.Unknown))) return undefined;
    for (const g of this.parts(given).filter((t) => t.flags & objects)) {
      const pair = `${g.id}:${forms.map((f) => f.id).join()}`;
      if (forms.some((f) => f.id === g.id) || this.seen.has(pair)) continue;
      this.seen.add(pair);
      const found = this.inOne(g, forms, at);
      // What was found is found again from the next place that gives the same.
      if (found) this.seen.delete(pair);
      if (found) return found;
    }
    return undefined;
  }
  private inOne(given: Type, forms: Type[], at: string): string | undefined {
    const items = (t: Type) => this.checker.getIndexInfosOfType(t).map((i) => i.valueType);
    if (this.checker.isArrayType(given)) return this.extra(items(given)[0] ?? given, forms.filter((f) => this.checker.isArrayType(f)).flatMap(items), `${at}[]`);
    for (const p of this.checker.getPropertiesOfType(given)) {
      const type = this.checker.getTypeOfSymbol(p);
      if (type.flags & TypeFlags.Undefined) continue;
      const here = at ? `${at}.${p.name}` : p.name;
      const known = forms.flatMap((f) => {
        const there = this.checker.getPropertyOfType(f, p.name);
        return there ? [this.checker.getTypeOfSymbol(there)] : items(f);
      });
      if (!known.length) return here;
      const deeper = this.extra(type, known, here);
      if (deeper) return deeper;
    }
    return undefined;
  }
}

/** The types of all inputs, from the generated file. */
function inputsOf(program: Program, checker: Checker, file: string): Set<number> {
  const found = new Set<number>();
  const look = (n: Node): void => {
    if (n.kind === SyntaxKind.InterfaceDeclaration && (n as unknown as { name: { text: string } }).name.text === "Ops") {
      const ops = checker.getTypeAtLocation(n);
      for (const op of ops ? checker.getPropertiesOfType(ops) : []) {
        const input = checker.getPropertyOfType(checker.getTypeOfSymbol(op), "input");
        if (input) found.add(checker.getTypeOfSymbol(input).id);
      }
    }
    n.forEachChild(look);
  };
  const source = program.getSourceFile(file);
  if (source) look(source);
  return found;
}

export function extras(root: string, only: (file: string) => boolean = () => true): { found: string[]; looked: number } {
  const config = join(root, "tsconfig.json");
  if (!existsSync(config)) throw new Error(`There is no ${config}.`);
  const api = new API({ cwd: root });
  try {
    const project = api.createSnapshot({ openProjects: [config] }).getProjects()[0];
    if (!project) throw new Error("TypeScript found no project.");
    const { program, checker } = project;
    const inputs = new Inputs(checker, inputsOf(program, checker, join(root, "src/api/ops.gen.ts")));
    const found: string[] = [];
    let looked = 0;
    for (const name of program.getSourceFileNames().filter((f) => f.startsWith(join(root, "src")) && !f.endsWith(".gen.ts") && only(f))) {
      const source = program.getSourceFile(name);
      if (!source) continue;
      const look = (n: Node): void => {
        const wanted = isExpression(n) ? checker.getContextualType(n as Expression) : undefined;
        const taken = wanted ? inputs.takes(wanted) : [];
        const given = taken.length ? checker.getTypeAtLocation(n) : undefined;
        if (given) {
          looked += 1;
          const extra = inputs.extra(given, taken);
          const line = source.text.slice(0, n.getStart(source)).split("\n").length;
          if (extra) found.push(`${relative(root, name)}:${line}: the operation does not take ${extra}`);
        }
        n.forEachChild(look);
      };
      look(source);
    }
    return { found: [...new Set(found)], looked };
  } finally {
    api.close();
  }
}

if (process.argv[1] === import.meta.filename) {
  const { found, looked } = extras(join(import.meta.dirname, ".."));
  if (!looked) throw new Error("No input was found, so nothing was checked.");
  for (const f of found) console.error(f);
  console.log(`${looked} inputs looked at, ${found.length} hold a field that is not taken.`);
  if (found.length) process.exit(1);
}
