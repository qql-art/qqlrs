import test from "node:test";
import assert from "node:assert/strict";
import { compare, blocks, changes } from "./pixels.mjs";
import { PNG } from "pngjs";
import { analyze } from "./analyze.mjs";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

test("comparison counts pixels once across multiple channels, including alpha", () => {
  const a = Buffer.from([0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]);
  const b = Buffer.from([0, 0, 0, 254, 1, 32, 0, 255, 0, 0, 33, 255]);
  const { metrics, heat } = compare(a, b, 3, 1);
  assert.equal(metrics.changed, 3);
  assert.equal(metrics.large, 1);
  assert.equal(metrics.max, 33);
  assert.equal(metrics.shift, 66 / 9);
  assert.equal(metrics.mae, 67 / 12);
  assert.deepEqual([...heat.slice(0, 4)], [8, 2, 1, 255]);
  assert.throws(() => compare(a, b, 2, 1));
});
test("edge changes cancel only in block metric", () => {
  const a = Buffer.alloc(256),
    b = Buffer.alloc(256);
  a[0] = b[4] = 255;
  assert.equal(compare(a, b, 8, 8).metrics.changed, 2);
  assert.deepEqual(blocks(a, b, 8, 8), { coarse: 0, peak: 0 });
  b.fill(0);
  a.fill(255);
  assert.deepEqual(blocks(a, b, 8, 8), { coarse: 255, peak: 255 });
});
test("fingerprints distinguish renderer drift and new mints", () => {
  const row = { seed: "same", js: "a", rs: "b" };
  assert.deepEqual(changes(row, row), []);
  assert.deepEqual(changes(row), ["new"]);
  assert.deepEqual(changes({ ...row, rs: "c" }, row), ["rs"]);
  assert.deepEqual(changes({ ...row, js: "d" }, row), ["js"]);
  assert.throws(() => changes({ ...row, seed: "other" }, row));
});
test("compare decoded pixels across PNG encodings, invalidate on input change", (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "qql-fixture-")) + "/";
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  for (const d of ["js", "rs", "diff"]) fs.mkdirSync(root + d);
  const img = { width: 8, height: 8, data: Buffer.alloc(256, 255) };
  const write = (dir, level) =>
    fs.writeFileSync(
      root + dir + "/1.png",
      PNG.sync.write(img, { deflateLevel: level })
    );
  write("js", 1);
  write("rs", 9);
  const ref = analyze(root, 1, 8, 8);
  assert.equal(ref.changed, 0);
  assert.equal(ref.js, ref.rs);
  assert.deepEqual(analyze(root, 1, 8, 8), ref);
  img.data[0] = 254;
  write("rs", 9);
  const next = analyze(root, 1, 8, 8);
  assert.equal(next.changed, 1);
  assert.deepEqual(changes(next, ref), ["rs"]);
  assert.throws(() => analyze(root, 1, 16, 8));
});

test("partial blocks include the last two rows and rightmost column", () => {
  const a = Buffer.alloc(9 * 10 * 4), b = Buffer.from(a);
  a[a.length - 4] = 120;
  assert.deepEqual(blocks(a, b, 9, 10), { coarse: 120 / 270, peak: 60 });
});
