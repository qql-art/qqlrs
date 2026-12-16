import test from "node:test";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { cliArtifact } from "./build.mjs";

const cli = {
  reason: "compiler-artifact",
  target: { name: "qql-cli", kind: ["bin"] },
  manifest_path: fileURLToPath(new URL("../Cargo.toml", import.meta.url)),
  executable: "/custom/build/qql-cli",
};
const stream = (...items) => items.map(item => JSON.stringify(item)).join("\n");

test("select the CLI path Cargo actually emitted", () => {
  assert.equal(cliArtifact(stream(
    { ...cli, target: { name: "qql", kind: ["lib"] }, executable: null },
    cli, { reason: "build-finished" },
  )), cli.executable);
});

test("reject missing, ambiguous, or unrelated binaries", () => {
  assert.throws(() => cliArtifact(stream({ ...cli, executable: null })), /one qql-cli/);
  assert.throws(() => cliArtifact(stream(cli, cli)), /one qql-cli/);
  assert.throws(() => cliArtifact(stream({ ...cli, manifest_path: "/other/Cargo.toml" })), /manifest/);
});
