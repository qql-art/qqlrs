import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

export function cliArtifact(messages) {
  const artifacts = messages.trim().split("\n").map(line => JSON.parse(line))
    .filter(m => m.reason === "compiler-artifact" && m.target.name === "qql-cli" &&
      m.target.kind.includes("bin") && m.executable);
  if (artifacts.length !== 1) throw Error("Expected one qql-cli build artifact");
  const [artifact] = artifacts;
  if (resolve(artifact.manifest_path) !== resolve(root, "Cargo.toml"))
    throw Error("Unexpected qql-cli manifest");
  return artifact.executable;
}

export function buildCli() {
  // Keep Cargo fingerprints separate from tests and other source checkouts.
  const messages = execFileSync("cargo", [
    "build", "--release", "--locked", "--bin", "qql-cli",
    "--target-dir", resolve(root, "target/compatibility-build"),
    "--message-format=json-render-diagnostics",
  ], { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], maxBuffer: 16 << 20 });
  return cliArtifact(messages);
}

export function checkout() {
  const git = (...args) => execFileSync("git", args, {
    cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
  }).trim();
  try {
    return { commit: git("rev-parse", "HEAD"), dirty: git("status", "--porcelain") !== "" };
  } catch {
    return null; // A source archive can still be identified by its binary hash.
  }
}
