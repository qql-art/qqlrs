# Print rendering benchmark

The test renders 12 minted seeds at 9600 × 12000 pixels, equivalent to a
32 × 40 inch print at 300 ppi. The sample includes the three README seeds,
four large-ring stress cases, all three golden images, and two dense pieces.
The mix deliberately stresses wide strokes. The total describes this batch
and should not be used to predict the average speedup across all mints.

## Render time in seconds

| QQL | JS | Rust | Rust with `--chunks 2x4` |
|---|---:|---:|---:|
| #237 | 7.00 | 2.46 | 0.84 |
| #200 | 11.13 | 7.04 | 1.84 |
| #198 | 8.40 | 5.83 | 1.26 |
| #103 | 2.00 | 1.78 | 0.60 |
| #248 | 2.57 | 1.65 | 0.41 |
| #326 | 2.75 | 2.52 | 0.56 |
| #284 | 6.74 | 5.74 | 1.10 |
| #77 | 2.67 | 1.52 | 0.41 |
| #219 | 2.61 | 1.48 | 0.44 |
| #234 | 1.13 | 0.61 | 0.30 |
| #5 | 5.15 | 3.66 | 0.83 |
| #337 | 3.38 | 2.31 | 0.64 |
| **Total** | 55.54 | 36.60 | 9.22 |

## Method

- Apple M4 with 16 GB RAM, macOS arm64, Rust 1.89 release builds. Each
  native run started a new process. The timer started before loading
  the color database and stopped when drawing returned.
- The earlier JS reference run used the [compatibility suite](../compatibility/README.md)
  vendor scripts in headless Chrome 159 with GPU acceleration disabled.
  Each seed ran in a new page after warming up with #219 at width 800.
  Timing included the draw call and a one-pixel readback to flush the canvas.
- Each cell represents one timed run. The Rust runs used commit
  `a493927` and ran serially. Totals use unrounded times. Small
  differences may be timing noise.
- All 12 Rust images matched between single and eight-chunk runs.
  The JavaScript timing is a performance reference. For pixel comparisons
  with JavaScript, see the [compatibility suite](../compatibility/README.md).

## Native memory at 1800 × 2250

We measured peak resident memory separately on the same Mac. Each build
rendered all 348 [minted seeds](../compatibility/minted.json) with default
settings at width 1800. Each seed ran in a fresh release process using
`art::draw`. The driver hashed the canvas in place and exited without
encoding a PNG. We collected each process’s maximum resident set size
with `wait4` on macOS, running up to four processes at a time.

| Peak memory per render | Before (fd3c32a) | Compact layout (a493927) |
|---|---:|---:|
| Median | 169.4 MiB | 32.7 MiB |
| 95th percentile | 510.9 MiB | 40.0 MiB |
| Maximum | 732.7 MiB (#138) | 67.8 MiB (#281) |

All 348 renders used less peak memory and matched their previous pixel
hashes. At print sizes the output buffer itself is much larger. A single
9600 × 12000 RGBA image requires about 439 MiB before accounting for
tiles, additional animation frames or PNG encoding.

## Repeat the native check

From the repository root, run the following command.

```sh
cargo run --locked --release --example print_benchmark
```

The example prints CSV timings for the current checkout and fails if any
pixel differs between the single and eight-chunk renders. It runs the batch
in one process and times color loading and drawing, excluding PNG encoding
and validation. To also check against saved full-size PNGs named by token ID
(e.g. `103.png`), append `-- /path/to/references` to the command.
