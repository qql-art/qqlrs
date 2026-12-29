import { createHash } from "node:crypto";
import assert from "node:assert/strict";

export const digest = (bytes) =>
  createHash("sha256").update(bytes).digest("hex");

export function compare(js, rs, width, height) {
  const count = width * height;
  assert.equal(js.length, count * 4);
  assert.equal(rs.length, count * 4);
  let changed = 0,
    large = 0,
    max = 0,
    shift = 0,
    total = 0;
  const heat = Buffer.alloc(count * 4);
  for (let i = 0; i < js.length; i += 4) {
    let error = 0;
    for (let c = i; c < i + 4; c++) {
      const d = Math.abs(js[c] - rs[c]);
      total += d;
      if (c < i + 3) shift += rs[c] - js[c];
      if (d > error) error = d;
    }
    if (error) changed++;
    if (error > 32) large++;
    if (error > max) max = error;
    // Max absolute channel difference. Compress brightness to reveal small errors.
    heat[i] = Math.min(255, error * 8);
    heat[i + 1] = Math.min(255, error * 2);
    heat[i + 2] = Math.min(255, error);
    heat[i + 3] = 255;
  }
  return {
    heat,
    metrics: {
      js: digest(js),
      rs: digest(rs),
      changed,
      large,
      max,
      shift: shift / (3 * count),
      mae: total / (4 * count),
    },
  };
}
export function changes(row, prior) {
  if (!prior) return ["new"];
  if (prior.seed !== row.seed) throw Error("Seed changed at #" + row.id);
  return ["js", "rs"].filter((k) => row[k] !== prior[k]);
}

// Compare mean RGB in 8x8 blocks to de-emphasize individual edge pixels.
// No threshold from this diagnostic participates in exact equality.
export function blocks(js, rs, width, height) {
  assert.equal(js.length, width * height * 4);
  assert.equal(rs.length, js.length);
  let sum = 0,
    peak = 0;
  for (let y = 0; y < height; y += 8)
    for (let x = 0; x < width; x += 8) {
      let r = 0,
        g = 0,
        b = 0;
      // Partial blocks contribute in proportion to their area to the mean.
      const w = Math.min(8, width - x), h = Math.min(8, height - y);
      for (let j = y; j < y + h; j++) {
        for (let i = (j * width + x) * 4, end = i + w * 4; i < end; i += 4) {
          r += js[i] - rs[i];
          g += js[i + 1] - rs[i + 1];
          b += js[i + 2] - rs[i + 2];
        }
      }
      sum += Math.abs(r) + Math.abs(g) + Math.abs(b);
      peak = Math.max(peak, Math.max(Math.abs(r), Math.abs(g), Math.abs(b)) / (w * h));
    }
  return { coarse: sum / (width * height * 3), peak };
}
