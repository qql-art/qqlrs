import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
for (const file of ["render.mjs", "compare.mjs"]) {
  try {
    execFileSync(process.execPath, [file, ...process.argv.slice(2)], {
      stdio: "inherit",
    });
  } catch (e) {
    process.exit(e.status || 1);
  }
}
