import fs from "node:fs";
import { analyze } from "./analyze.mjs";
import assert from "node:assert/strict";
import { changes } from "./pixels.mjs";
import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const legacy = process.argv.includes("--legacy");
const root = !legacy ? "../target/compatibility-v0.2.0/" : "../target/compatibility/";
const read = (file) => JSON.parse(fs.readFileSync(file));
const { config, seeds, block, rustHash, source } = read(root + "run.json");
const fixture = read("minted.json");
assert.deepEqual(seeds, fixture.seeds);
assert.equal(block, fixture.block);
assert.ok(seeds.length > 0);
assert.equal(new Set(seeds).size, seeds.length);
const { width, height } = config;
const baselinePath = legacy ? "legacy-baseline.json" : "baseline.json";
const baseline = fs.existsSync(baselinePath) ? read(baselinePath) : null;
const originalPath = "../target/compatibility/report.json";
const original =
  !legacy && fs.existsSync(originalPath) ? read(originalPath) : null;
const rows = [];
fs.mkdirSync(root + "diff", { recursive: true });
for (const [index, seed] of seeds.entries()) {
  const id = index + 1;
  const metrics = analyze(root, id, width, height);
  const row = { id, seed, ...metrics };
  row.drift = changes(row, baseline?.rows[index]);
  const before = original?.rows[index];
  if (before && before.seed === seed && before.js === row.js) {
    row.before = {
      mae: before.mae,
      shift: before.shift,
      changed: before.changed,
    };
    row.improvement = before.mae - row.mae;
  }
  rows.push(row);
}
const report = { config, block, rustHash, source, rows, legacy };
if (process.argv.includes("--record")) {
  // Produce a review candidate. Never auto-accept a change to the sentinel.
  const candidate = {
    config,
    block,
    rustHash,
    rows: rows.map(({ id, seed, js, rs }) => ({ id, seed, js, rs })),
  };
  fs.writeFileSync(
    root + "candidate.json",
    JSON.stringify(candidate, null, 2) + "\n"
  );
}
const json = JSON.stringify(report, null, 2) + "\n";
fs.writeFileSync(root + "report.json", json);
fs.writeFileSync(
  root + "index.html",
  fs
    .readFileSync("report.html", "utf8")
    .replace("QQL_EMBEDDED_REPORT", () =>
      JSON.stringify(report).replaceAll("<", "\\u003c")
    )
);
const drift = rows.filter((r) => r.drift.length);
const diff = rows.filter((r) => r.changed);
console.log(diff.length, "of", rows.length, "differ across renderers.");
console.log("Review", root + "index.html");
if (baseline) {
  if (!Object.keys(config).every((k) => config[k] === baseline.config[k]))
    console.warn("Reference environment changed. Check config in report.json.");
  if (baseline.rows.length > rows.length) throw Error("Incomplete snapshot");
  if (drift.length)
    console.error(
      "Baseline differences:",
      drift.map((r) => r.id + "(" + r.drift.join("+") + ")").join(" ")
    );
  else console.log("All renderer fingerprints match baseline.");
}
if (
  !baseline ||
  drift.length ||
  (process.argv.includes("--strict") && diff.length)
)
  process.exitCode = 1;
