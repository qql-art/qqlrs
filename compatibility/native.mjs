import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs, promisify } from "node:util";
import { PNG } from "pngjs";
import { buildCli } from "./build.mjs";
import { digest } from "./pixels.mjs";

const read = (name) => JSON.parse(fs.readFileSync(new URL(name, import.meta.url)));
const { seeds } = read("minted.json");
const { rows, config } = read("baseline.json");
assert.ok(seeds.length > 0);
assert.deepEqual(rows.map((r) => r.seed), seeds, "Review the minted seed baseline");
rows.forEach((row, i) => assert.equal(row.id, i + 1));
const samples = read("marketplace.json");
assert.ok(samples.length > 0 && samples.some((r) => r.print));
assert.equal(new Set(samples.map((r) => r.seed)).size, samples.length);
const { values } = parseArgs({ options: { print: { type: "boolean" }, cli: { type: "string" } } });
const cases = values.print
  ? samples.filter((r) => r.print).map((r) => ({
      label: "Print sample " + r.sample, seed: r.seed, rs: r.print, width: 9600, height: 12000,
    }))
  : [
      ...rows.map((r) => ({
        label: "#" + r.id, seed: r.seed, rs: r.rs, width: config.width, height: config.height,
      })),
      ...samples.map((r) => ({
        label: "Site sample " + r.sample, seed: r.seed, rs: r.site, width: 1800, height: 2250,
      })),
    ];
const cli = values.cli ?? buildCli();
const run = promisify(execFile);
const failures = [];
const queue = cases.values();

async function worker() {
  const dir = fs.mkdtempSync(join(tmpdir(), "qql-"));
  try {
    for (const row of queue) {
      const path = join(dir, "render.png");
      try {
        await run(cli, [row.seed, "--width", String(row.width), "-o", path], {
          timeout: values.print ? 300000 : 120000,
        });
        const img = PNG.sync.read(fs.readFileSync(path));
        assert.equal(img.width, row.width);
        assert.equal(img.height, row.height);
        assert.equal(digest(img.data), row.rs, "RGBA hash changed");
        fs.unlinkSync(path);
      } catch (error) {
        console.error(row.label, error.message);
        failures.push(row.label);
      }
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

await Promise.all(Array.from({ length: values.print ? 1 : 4 }, worker));
console.log(cases.length - failures.length, "of", cases.length, "Rust renders match baseline");
if (failures.length) process.exitCode = 1;
