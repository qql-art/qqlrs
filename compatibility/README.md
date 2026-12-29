# Minted QQL compatibility suite

Every row in `minted.json` is an Ethereum mainnet seed from the indicated finalized block.
Token IDs are one-based array positions. The fixture is independent of the QQL website and
does not require a network connection on subsequent runs.

## Run

Use Node 22, npm, stable Rust with Cargo, Google Chrome, and a sibling QQL monorepo.
Set `QQL_REPO` to its absolute path if it is not ../qql relative to qqlrs.
The reference uses qql-art/qql at 18d147c8e498f354b04b157889aa4b07aada63c4.
The comparison invokes the default CLI with no special rendering flags.

From this directory:

```sh
npm ci --ignore-scripts
npm test
npm run compare
```

The comparison builds the CLI in `target/compatibility-build` under the
repository root and runs a copy of the executable Cargo reports. The report
records its SHA-256 hash and, when available, the Git commit and whether
the working tree had changes.

Open `../target/render-comparison/index.html` locally. The report uses relative image paths.
The machine-readable file next to it is `report.json`. Rendering hundreds of images
can take several minutes and uses about 2 GB of disk. Use `JOBS=2 npm run compare`
to lower concurrency from the default of five. Avoid concurrent runs in the same checkout.

The JavaScript reference is the monorepo's vendored qql.min.js and p5.min.js in
headless Chrome with GPU acceleration disabled. The canvas is captured as a lossless
PNG before any WebP compression. This tests that specific JS environment, not the
historical token JPEGs or every browser. The native CLI renders with default
settings. The suite compares 800 × 1000 decoded RGBA pixels at full precision.
File metadata and compression choices do not affect the results.

## Check Rust without a browser

After `npm ci --ignore-scripts`, run `npm run native` from this directory.
This is also the CI check. It builds the current CLI, renders each minted seed
to a temporary PNG and compares the decoded RGBA hash with the reviewed
Rust output in `baseline.json`. It needs neither Chrome nor the monorepo.
Use the full comparison above to evaluate changes against JavaScript.

## Interpreting failures

- `npm run compare` rebuilds and renders **all Rust images**. It exits nonzero on
  missing or invalid renders, new seeds or any changed JS or Rust pixel hash.
  This makes a one-pixel change in either implementation visible even when
  the two implementations already disagree. A changed hash needs investigation,
  including when it is an intentional improvement.
- `npm run compare -- --strict` also fails if any JavaScript and Rust pixels differ.
- `npm run check` re-analyzes the last completed run without rendering again.
  Use `npm run check -- --strict` to check exact equality on that run.
- Cached JS PNGs are keyed by seed, size, reference script hashes, platform,
  architecture, Chrome version and the PNG checksum. Use
  `REFRESH_JS=1 npm run compare` to force a fresh reference. Browser or library
  upgrades may change rasterization. Check which side changed before accepting.
- The report ranks by average absolute differences of 8 × 8 block means in RGB.
  Use peak block error to examine localized differences. These are review aids,
  not pass/fail thresholds. The heatmap emphasizes small errors and may make
  antialiasing look dramatic. Click an image, then press 1 / 2 to flip in place.
- `node review-test.mjs` smoke-tests the report UI in Chrome.

## Maintain the fixtures

Run `npm run snapshot` with curl and network access to include new mints. The script
reads tokenSeed from sequential IDs until the first missing token and checks the
old list is an unchanged prefix. Set ETH_RPC to use another mainnet endpoint.
Review the fixture diff, then rerun the suite.

After reviewing the results, `npm run check -- --record` writes a candidate at
`../target/render-comparison/candidate.json` and still checks the old baseline.
Inspect its diff against baseline.json. Only replace baseline.json if the changes
are accepted. Run `npm run check` again to verify the new baseline. Do not store
the generated PNGs in git.

## Reference results

At block 26639297 on Chrome 159.0.8154.113, macOS arm64, qqlrs 0.2.0
matched 237 of 348 images exactly. Mean absolute RGBA channel error was
0.00000984 on a 0–255 scale. Of the 8,004 differing pixels, 7,817 had a maximum
channel error of one. These measurements apply to the reference environment.

## Higher resolution checks

`npm run native` also checks 13 public marketplace seeds at 1800 × 2250.
The sample numbers in [marketplace.json](marketplace.json) are local review
IDs, independent of token IDs. Each row pins the seed and SHA-256 of decoded
Rust RGBA bytes. No live marketplace access is required. The selection covers
wide strokes, dense and empty layouts, and seeds with and without the usual
`ffff1` marker. Sample 4 has 447,258 accepted points and sample 104 has none.

Run `npm run native -- --print` separately for the five 9600 × 12000
fingerprints. This serial check uses the single-chunk CLI. Each raw image
occupies about 439 MiB, with additional memory needed to decode the PNG.
The print hashes were recorded using `--chunks 2x4`, so the check also
detects differences between these two layouts. Review any mismatch against
the original JS at the same width before changing a fingerprint.

### Wide stroke verification

We selected 32 of 128 published seeds for site-resolution comparisons,
eight each from the newest, oldest, lowest-price and highest-price groups.
The five cases with the most differing pixels at width 1800 in f956cd1
(samples 70, 100, 33, 6 and 101) also served as print stress tests.
Both Rust builds used the same JS references from Chrome 159.0.8154.113
on macOS arm64 with GPU acceleration disabled.

| Comparison with JS | Before (f956cd1) | Revised wide strokes |
|---|---:|---:|
| Changed pixels across 32 site images (129,600,000 pixels) | 176,284 | 93,535 |
| Maximum channel error at site resolution | 64 | 18 |
| Changed pixels across five prints (576,000,000 pixels) | 21,677,434 | 962,731 |
| Print pixels with any channel error above 32 | 172,299 | 23 |
| Maximum channel error at print resolution | 176 | 42 |

The site and print samples are intentionally different. These counts measure
improvement on each fixed set and do not estimate the error rate of a random
QQL. Wide stroke coverage and rounding can still differ from Chrome, especially
near clipped contours. The block diagnostic includes partial blocks along the
right and bottom edges, weighted by area.
