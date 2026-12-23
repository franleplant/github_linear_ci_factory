import assert from "node:assert/strict";
import { test } from "node:test";
import { add, show, total } from "../src/cart.js";

const green = { name: "Green tea", price: 450 };
const black = { name: "Black tea", price: 380 };

test("one of each costs their prices together", () => {
  assert.equal(total(add(add([], green), black)), 830);
});
test("the same tea again is one line", () => {
  assert.equal(add(add([], green), green).length, 1);
});
test("prices are shown with two decimals", () => {
  assert.equal(show(450), "4.50");
});
