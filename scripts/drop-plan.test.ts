// node --test scripts/drop-plan.test.ts  (run by scripts/check.sh)
import { test } from "node:test";
import assert from "node:assert/strict";
import { planDrop, webLink } from "../app/src/lib/dropPlan.ts";

const drag = (x: Partial<Parameters<typeof planDrop>[0]>) => planDrop({ files: [], uri: "", html: "", text: "", ...x });
const png = { name: "lamp.png", type: "image/png" };
const pdf = { name: "a.pdf", type: "application/pdf" };
const page = "https://lamps.example/guide";

test("a picture from a web page is one thing, though it comes with an address, HTML and text", () => {
  const src = "https://lamps.example/lamp.png";
  assert.deepEqual(drag({ files: [png], uri: src, html: `<img src="${src}">`, text: src }), { kind: "picture", index: 0, url: src });
  // One drawn by the page has no address.
  assert.deepEqual(drag({ files: [png], html: '<img src="data:image/png;base64,AA">' }), { kind: "picture", index: 0, url: "" });
});

test("files from a folder stay files, pictures too", () => {
  assert.deepEqual(drag({ files: [png] }), { kind: "files" });
  assert.deepEqual(drag({ files: [png, pdf] }), { kind: "files" });
  assert.deepEqual(drag({ files: [{ name: "Shop.url", type: "" }] }), { kind: "files" });
});

test("a link keeps its words", () => {
  const link = (x: object) => drag({ uri: page, text: page, ...x });
  assert.deepEqual(link({ html: `<a href="${page}">The <b>buying</b>\n guide &amp; more</a>` }), { kind: "link", url: page, title: "The buying guide & more" });
  assert.deepEqual(link({}), { kind: "link", url: page, title: "" });
  assert.deepEqual(link({ files: [{ name: "The guide.url", type: "" }] }), { kind: "link", url: page, title: "The guide" });
  assert.equal(drag({ uri: `# a note\r\n${page}\r\n` }).kind, "link");
  // An address typed somewhere and dragged as text is a link as well.
  assert.equal(drag({ text: ` ${page} ` }).kind, "link");
});

test("text is text, and nothing is nothing", () => {
  assert.deepEqual(drag({ text: "Sit it above your eyes" }), { kind: "text", text: "Sit it above your eyes" });
  assert.equal(drag({ text: `Look at ${page} today` }).kind, "text");
  assert.equal(drag({ text: " \n " }).kind, "none");
  assert.equal(drag({ uri: "file:///C:/a.txt" }).kind, "none");
  for (const s of ["javascript:alert(1)", "file:///C:/a", "https://", "lamps.example"]) assert.equal(webLink(s), "", s);
});
