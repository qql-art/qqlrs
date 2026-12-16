import { chromium } from "playwright-core";
import fs from "node:fs";
import { createHash } from "node:crypto";
import { buildCli, checkout } from "./build.mjs";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const { seeds, block } = JSON.parse(fs.readFileSync("minted.json"));
const width = 800;
const legacy = process.argv.includes("--legacy");
const out = !legacy ? "../target/compatibility-v0.2.0" : "../target/compatibility";
const sha = (data) => createHash("sha256").update(data).digest("hex");
const executable = process.platform === "win32" ? "qql-cli.exe" : "qql-cli";
if (legacy && !process.env.QQL_LEGACY_BIN) throw Error("Set QQL_LEGACY_BIN to the 0.1.0 executable for --legacy");
const jobs = Number(process.env.JOBS || 5);
if (!Number.isInteger(jobs) || jobs < 1 || jobs > 16)
  throw Error("JOBS must be 1 to 16");
const vendor = resolve(
  process.env.QQL_REPO || "../../qql",
  "apps/api/src/vendor"
);
const js = fs.readFileSync(vendor + "/qql.min.js", "utf8"),
  p5 = fs.readFileSync(vendor + "/p5.min.js", "utf8");
const source = legacy ? null : checkout();
const rust = legacy ? process.env.QQL_LEGACY_BIN : buildCli();
const browser = await chromium.launch({
  channel: "chrome",
  args: ["--disable-gpu"],
});
try {
  const config = {
    width,
    height: (width * 5) / 4,
    chrome: browser.version(),
    platform: process.platform,
    arch: process.arch,
    js: sha(js),
    p5: sha(p5),
    mode: "cpu-v1",
  };
  const ref = sha(JSON.stringify(config));
  // Cargo test can relink target/release/qql-cli while the suite runs.
  // Use one immutable snapshot for all workers and fingerprint that copy.
  fs.mkdirSync(out, { recursive: true });
  const binary = resolve(out, executable);
  fs.copyFileSync(rust, binary);
  const rustHash = sha(fs.readFileSync(binary));
  console.log("Renderer", source ?? "external build", rustHash);
  fs.mkdirSync(out + "/js", { recursive: true });
  fs.mkdirSync(out + "/rs", { recursive: true });
  const queue = seeds.map((seed, i) => ({ id: i + 1, seed }));
  const errors = [];
  let done = 0;
  async function worker() {
    let page;
    while (queue.length) {
      const { id, seed } = queue.shift();
      const a = out + "/js/" + id + ".png",
        b = out + "/rs/" + id + ".png";
      const key = a + ".key",
        signature = ref + seed;
      try {
        const cached =
          fs.existsSync(key) &&
          fs.existsSync(a) &&
          fs.readFileSync(key, "utf8") === signature + sha(fs.readFileSync(a));
        if (!cached || process.env.REFRESH_JS === "1") {
          if (!page) {
            page = await browser.newPage();
            await page.addScriptTag({ content: p5 });
            await page.addScriptTag({
              content: "var module={exports:{}};" + js,
            });
          }
          const png = await page.evaluate(
            ({ seed, width }) =>
              new Promise((resolve, reject) => {
                const timer = setTimeout(
                  () => reject(Error("p5 timeout")),
                  120000
                );
                new p5((p) => {
                  module.exports.default(p, width, async () => {});
                  const draw = p.draw;
                  p.draw = async () => {
                    try {
                      await draw(seed);
                      resolve(p.canvas.toDataURL("image/png").split(",")[1]);
                    } catch (e) {
                      reject(e);
                    } finally {
                      clearTimeout(timer);
                      p.remove();
                    }
                  };
                });
              }),
            { seed, width }
          );
          const bytes = Buffer.from(png, "base64");
          fs.writeFileSync(a, bytes);
          fs.writeFileSync(key, signature + sha(bytes));
        }
        await promisify(execFile)(
          binary,
          [seed, "--width", String(width), "-o", b],
          { timeout: 120000 }
        );
        done++;
        if (done % 10 === 0) console.log(done, "/", seeds.length);
      } catch (e) {
        errors.push(id);
        console.error(id, e.message);
        if (page) await page.close().catch(() => {});
        page = null;
      }
    }
  }
  fs.rmSync(out + "/run.json", { force: true });
  await Promise.all(Array.from({ length: jobs }, worker));
  if (errors.length) throw Error("Failed token IDs: " + errors.join(","));
  if (sha(fs.readFileSync(binary)) !== rustHash) throw Error("Renderer changed during run");
  fs.writeFileSync(
    out + "/run.json",
    JSON.stringify({ config, block, rustHash, source, seeds, legacy }, null, 2)
  );
} finally {
  await browser.close();
}
