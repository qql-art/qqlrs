import { compare, blocks, digest } from "./pixels.mjs";
import { PNG } from "pngjs";
import fs from "node:fs";
import assert from "node:assert/strict";

export function analyze(root, id, width, height) {
  const read = (kind) => fs.readFileSync(root + kind + "/" + id + ".png");
  const a = read("js"),
    b = read("rs");
  const version = digest(
    fs.readFileSync(new URL("pixels.mjs", import.meta.url))
  );
  const key = [version, width, height, digest(a), digest(b)].join(":");
  const diff = root + "diff/" + id + ".png",
    cache = diff + ".json";
  if (fs.existsSync(cache) && fs.existsSync(diff)) {
    const prior = JSON.parse(fs.readFileSync(cache));
    if (Number.isFinite(prior.metrics.shift) && prior.key === key && prior.image === digest(fs.readFileSync(diff)))
      return prior.metrics;
  }
  const decode = (bytes) => {
    const img = PNG.sync.read(bytes);
    assert.equal(img.width, width);
    assert.equal(img.height, height);
    return img.data;
  };
  const js = decode(a),
    rs = decode(b);
  const { heat, metrics } = compare(js, rs, width, height);
  Object.assign(metrics, blocks(js, rs, width, height));
  const bytes = PNG.sync.write(
    { width, height, data: heat },
    { deflateLevel: 1, filterType: 0 }
  );
  fs.writeFileSync(diff, bytes);
  fs.writeFileSync(
    cache,
    JSON.stringify({ key, metrics, image: digest(bytes) })
  );
  return metrics;
}
