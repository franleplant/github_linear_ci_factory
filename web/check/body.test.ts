import assert from "node:assert/strict";
import { test } from "node:test";
import { MOST, places } from "../src/ui/matter.ts";

test("every part of a body touches its core and stays in the picture, however many there are", () => {
  for (let n = 2; n <= MOST; n++) {
    for (let broken = 0; broken < n; broken++) {
      const [core, ...rest] = places(n, (i) => i === broken);
      assert.ok(core);
      for (const p of rest) {
        const away = Math.hypot(p.x, p.y, p.z);
        assert.ok(away < core.r + p.r, `${n} parts: one floats off`);
        assert.ok(away > Math.abs(core.r - p.r), `${n} parts: one is hidden in the core`);
        assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y)) + p.r <= 1, `${n} parts: one is cut off`);
      }
    }
  }
});
test("a part that is broken stands further out than when it holds", () => {
  const out = (b: boolean) => Math.hypot(places(6, () => b)[3]?.x ?? 0, places(6, () => b)[3]?.y ?? 0);
  assert.ok(out(true) > out(false));
});
