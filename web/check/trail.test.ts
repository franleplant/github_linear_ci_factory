// Moving around: every page that someone came through is on screen once, in the menu or as an edge.
import { deepStrictEqual, strictEqual } from "node:assert";
import { test } from "node:test";
import { type Stop, gone, pageOf, parted, shapesOf } from "../src/ui/trail.ts";

const kind = (to: (id: string) => string) => ({ kinds: [{ to }] });
const shapes = shapesOf([kind((id) => `/tickets/t/${id}`), kind((id) => `/pulls/${id}`), kind((id) => `/code/app/commit/${id}`)] as unknown as Parameters<typeof shapesOf>[0]);
const walk = (...to: string[]): Stop[] => to.reduce<Stop[]>((way, x, i) => gone(way, x, "PUSH", i, shapes), []);
const pages = (way: Stop[]) => way.map((s) => s.page);

test("the tabs of a thing are one page, and two things are two", () => {
  strictEqual(pageOf("/pulls/12/code#line", shapes), "/pulls/12");
  strictEqual(pageOf("/tickets/yours?sort=age", shapes), "/tickets");
  strictEqual(pageOf("/home?a=b&need=ask-1", shapes), "/home?need=ask-1");
  strictEqual(pageOf("/chat/c/general", shapes), "/chat");
});

test("what is opened comes after, and what is on the way already is gone back to", () => {
  const way = walk("/home", "/pulls/12", "/tickets/t/ab1", "/pulls/12/code");
  deepStrictEqual(pages(way), ["/home", "/pulls/12"]);
  strictEqual(way.at(-1)?.to, "/pulls/12/code");
});

test("the first page of an area begins a new way", () => {
  deepStrictEqual(pages(walk("/home", "/pulls/12", "/tickets")), ["/tickets"]);
});

test("someone who came by a link has the list to go back to", () => {
  deepStrictEqual(pages(walk("/pulls/12")), ["/pulls", "/pulls/12"]);
});

test("one step in, the menu says where they began and there is no edge", () => {
  const { began, edges } = parted(walk("/tickets/yours", "/tickets/t/ab1"), "/tickets");
  strictEqual(began?.to, "/tickets/yours");
  deepStrictEqual(edges, []);
});

test("what was opened since is an edge, and the page on screen is not", () => {
  const { began, edges } = parted(walk("/home", "/pulls/12", "/tickets/t/ab1"), "/home");
  strictEqual(began?.page, "/home");
  deepStrictEqual(pages(edges), ["/pulls/12"]);
});

test("where the menu does not have the first page itself, that is an edge too", () => {
  const { began, edges } = parted(walk("/members", "/tickets/t/ab1"), undefined);
  strictEqual(began, undefined);
  deepStrictEqual(pages(edges), ["/members"]);
});

test("on the first page there is nothing to go back to", () => {
  deepStrictEqual(parted(walk("/tickets"), "/tickets"), { began: undefined, edges: [] });
});

test("whoever made something with a form goes back to the list, and not to the form", () => {
  deepStrictEqual(walk("/tickets", "/tickets/new", "/tickets/t/ab1").map((s) => s.to), ["/tickets", "/tickets/t/ab1"]);
  deepStrictEqual(walk("/pulls", "/pulls/12", "/code/new", "/code/app").map((s) => s.to), ["/pulls", "/pulls/12", "/code/app"]);
  deepStrictEqual(walk("/home", "/pulls/12", "/tickets/t/ab1", "/pulls/new?branch=x", "/pulls/13").map((s) => s.to), ["/home", "/pulls/12", "/tickets/t/ab1", "/pulls/13"]);
});
