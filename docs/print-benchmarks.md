# Print rendering benchmark

The test renders 12 minted seeds at 9600 × 12000 pixels, equivalent to a
32 × 40 inch print at 300 ppi. The sample includes the three README seeds,
four large-ring stress cases, all three golden images, and two dense pieces.
The mix deliberately stresses wide strokes. The total describes this batch
and should not be used to predict the average speedup across all mints.

## Render time in seconds

| QQL | JS | Rust | Rust with `--chunks 2x4` |
|---|---:|---:|---:|
| #237 | 7.00 | 3.02 | 0.89 |
| #200 | 11.13 | 8.78 | 1.83 |
| #198 | 8.40 | 5.94 | 1.38 |
| #103 | 2.00 | 1.84 | 0.59 |
| #248 | 2.57 | 1.68 | 0.45 |
| #326 | 2.75 | 2.52 | 0.57 |
| #284 | 6.74 | 5.40 | 1.15 |
| #77 | 2.67 | 1.51 | 0.42 |
| #219 | 2.61 | 1.48 | 0.47 |
| #234 | 1.13 | 0.61 | 0.31 |
| #5 | 5.15 | 3.49 | 0.85 |
| #337 | 3.38 | 2.30 | 0.67 |
| **Total** | 55.54 | 38.58 | 9.58 |

## Method

- Apple M4 with 16 GB RAM, macOS arm64, Rust 1.89 release builds. Each
  native run started a new process. The timer started before loading
  the color database and stopped when drawing returned.
- The earlier JS reference run used the [compatibility suite](../compatibility/README.md)
  vendor scripts in headless Chrome 159 with GPU acceleration disabled.
  Each seed ran in a new page after warming up with #219 at width 800.
  Timing included the draw call and a one-pixel readback to flush the canvas.
- Each cell represents one timed run. The Rust runs used commit
  `3a63043` and ran serially. Totals use unrounded times. Small
  differences may be timing noise. Single-chunk #200 was unusually slow
  in this batch. Two follow-up runs took 7.03 s and 7.02 s. The table
  retains the original measurement.
- All 12 Rust images matched between single and eight-chunk runs.
  The JavaScript timing is a performance reference. For pixel comparisons
  with JavaScript, see the [compatibility suite](../compatibility/README.md).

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
