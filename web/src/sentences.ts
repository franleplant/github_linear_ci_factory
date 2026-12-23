const shapes = new WeakMap<object, [RegExp, string][]>();

/**
 * Translates a sentence that already has names filled in, by its shape: `{0} holds this ticket
 * now.` in the catalog stands for every name. Without a translation, the sentence stays as it is.
 */
export function byShape(catalog: Record<string, string>, sentence: string): string {
  const exact = catalog[sentence];
  if (exact) return exact;
  let known = shapes.get(catalog);
  if (!known) {
    known = Object.keys(catalog)
      .filter((k) => k.includes("{0}"))
      // The most particular first, because `{0}.` fits everything.
      .sort((a, b) => b.length - a.length)
      .map((k) => [new RegExp(`^${k.replace(/[.*+?^$()|[\]\\]/g, "\\$&").replace(/\{\d\}/g, "(.+?)")}$`, "s"), k]);
    shapes.set(catalog, known);
  }
  for (const [shape, key] of known) {
    const found = shape.exec(sentence)?.slice(1);
    if (found)
      return (catalog[key] || key).replace(/\{(\d)\}/g, (_, n: string) => {
        const part = found[Number(n)] ?? "";
        return catalog[part] || part;
      });
  }
  return sentence;
}
