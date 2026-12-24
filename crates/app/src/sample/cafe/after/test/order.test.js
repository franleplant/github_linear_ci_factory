import assert from "node:assert/strict";
import { test } from "node:test";
import { change, total } from "../src/order.js";

test("an order is the sum of what is in it", () => {
  assert.equal(total({ coffee: 2, cake: 1 }), 950);
  assert.equal(total({}), 0);
});

test("nobody orders what is not on the menu", () => {
  assert.throws(() => total({ soup: 1 }), /no soup/);
});

test("the change is what was paid too much", () => {
  assert.equal(change(1000, 950), 50);
});

test("paying too little is refused, for every amount up to the price", () => {
  for (let paid = 0; paid < 950; paid++) assert.throws(() => change(paid, 950), new RegExp(`^Error: ${950 - paid} cents`));
  assert.equal(change(950, 950), 0);
});
