import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright-core";
const path = process.argv[2] || "../target/compatibility-v0.2.0/index.html";
const browser = await chromium.launch({ channel: "chrome" });
try {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 900 },
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(pathToFileURL(path).href);
  await page.locator("#find").fill("6");
  assert.equal(await page.locator("#title").innerText(), "QQL #6");
  await page.locator("#find").fill("");
  await page.selectOption("#sort", "id");
  await page.locator("#next").click();
  assert.equal(await page.locator("#title").innerText(), "QQL #7");
  await page.keyboard.press("2");
  assert.ok(await page.locator("#zoom").isVisible());
  await page.keyboard.press("Escape");
  await page.selectOption("#filter", "equal");
  console.log("Pixel-identical:", await page.locator("#count").innerText());
  await page.selectOption("#filter", "all");
  await page.selectOption("#sort", "coarse");
  await page.locator("#list button").first().click();
  await page.evaluate(() =>
    Promise.all(
      [...document.querySelectorAll("#art img")].map((img) => img.decode())
    )
  );
  if (await page.locator("#toggle").isVisible()) {
    await page.locator("#find").fill("210");
    for (const mode of ["qqlrs 0.1.0", "qqlrs 0.2.0"]) {
      await page.locator("#toggle").click();
      assert.equal(await page.locator("figcaption").nth(1).innerText(), mode);
      await page.evaluate(() => Promise.all(
        [...document.querySelectorAll("#art img")].map((img) => img.decode())
      ));
    }
    await page.locator("#find").fill("");
    await page.selectOption("#sort","improvement");
    await page.screenshot({ path: "../target/version-review.png" });
  } else {
    await page.screenshot({ path: "../target/review.png" });
  }
  assert.deepEqual(errors, []);
  console.log(await page.locator("#summary").innerText());
} finally {
  await browser.close();
}
