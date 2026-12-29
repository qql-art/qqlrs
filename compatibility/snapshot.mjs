import { execFileSync } from "node:child_process";
import fs from "node:fs";
import assert from "node:assert/strict";

const contract = "0x845dd2a7ee2a92a0518ab2135365ed63fdba0c88";
function rpc(requests) {
  const data = requests.map(({ method, params }, id) => ({
    jsonrpc: "2.0",
    method,
    params,
    id,
  }));
  const response = JSON.parse(
    execFileSync("curl", [
      "-fsS",
      "--max-time",
      "45",
      "--retry",
      "3",
      "-H",
      "Content-Type: application/json",
      "--data",
      JSON.stringify(data),
      process.env.ETH_RPC ?? "https://ethereum-rpc.publicnode.com",
    ])
  );
  assert.equal(response.length, data.length);
  return data.map(({ id }) => {
    const row = response.find((x) => x.id === id);
    assert.ok(row?.result, JSON.stringify(row?.error));
    return row.result;
  });
}
const [chain, header] = rpc([
  { method: "eth_chainId", params: [] },
  { method: "eth_getBlockByNumber", params: ["finalized", false] },
]);
assert.equal(chain, "0x1");
const block = header.number;
const seeds = [];
for (let first = 1; ; first += 40) {
  // QQL.mintTo issues contiguous IDs starting at 1. A missing tokenSeed returns zero.
  const batch = rpc(
    Array.from({ length: 40 }, (_, i) => ({
      method: "eth_call",
      params: [
        {
          to: contract,
          data: "0x5f516836" + (first + i).toString(16).padStart(64, "0"),
        },
        block,
      ],
    }))
  );
  for (const seed of batch) assert.match(seed, /^0x[0-9a-f]{64}$/);
  const end = batch.findIndex((s) => BigInt(s) === 0n);
  if (end < 0) {
    seeds.push(...batch);
    continue;
  }
  assert.ok(batch.slice(end).every((s) => BigInt(s) === 0n));
  seeds.push(...batch.slice(0, end));
  break;
}
assert.ok(seeds.length > 0 && new Set(seeds).size === seeds.length);
if (fs.existsSync("minted.json")) {
  const old = JSON.parse(fs.readFileSync("minted.json")).seeds;
  assert.deepEqual(seeds.slice(0, old.length), old);
}
fs.writeFileSync(
  "minted.json",
  JSON.stringify(
    { chain: 1, contract, block: Number(block), hash: header.hash, seeds },
    null,
    2
  ) + "\n"
);
console.log(seeds.length, "tokens at", Number(block));
