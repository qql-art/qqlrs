import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { PNG } from "pngjs";
import { buildCli } from "./build.mjs";
import { digest } from "./pixels.mjs";

const read = (name) => JSON.parse(fs.readFileSync(new URL(name, import.meta.url)));
const { seeds } = read("minted.json");
const { rows, config } = read("baseline.json");
assert.ok(seeds.length > 0);
assert.deepEqual(rows.map((r) => r.seed), seeds, "Review the minted seed baseline");
const cli = buildCli();
const run = promisify(execFile);
const failures = [];
const queue = rows.entries();

async function worker() {
  const dir = fs.mkdtempSync(join(tmpdir(), "qql-"));
  try {
    for (const [index, row] of queue) {
      const id = index + 1;
      const path = join(dir, id + ".png");
      try {
        assert.equal(row.id, id);
        await run(cli, [row.seed, "--width", String(config.width), "-o", path], {
          timeout: 120000,
        });
        const img = PNG.sync.read(fs.readFileSync(path));
        assert.equal(img.width, config.width);
        assert.equal(img.height, config.height);
        assert.equal(digest(img.data), row.rs, "RGBA hash changed");
        fs.unlinkSync(path);
      } catch (error) {
        console.error("#" + id, error.message);
        failures.push(id);
      }
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

await Promise.all(Array.from({ length: 4 }, worker));
console.log(rows.length - failures.length, "of", rows.length, "Rust renders match baseline");
if (failures.length) process.exitCode = 1;
