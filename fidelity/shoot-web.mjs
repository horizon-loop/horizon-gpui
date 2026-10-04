/* Screenshots DOM HorizonUI preview stories (served by fidelity/web on :$FIDELITY_PORT, default 5199) at 2x.
 * Usage: node fidelity/shoot-web.mjs <outDir> <Component/Story[@width],...> [light|dark|both]
 * Writes <outDir>/<Component>--<Story>--<theme>.png, cropped to the story box. `@width` renders the story box as a
 * block of that CSS width (width-filling components otherwise collapse to their narrowest size). */
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";

const require = createRequire(resolve(import.meta.dirname, "../../horizon-ui/package.json"));
const { chromium } = require("playwright");

const [out, list, themeArg = "both"] = process.argv.slice(2);
const port = process.env.FIDELITY_PORT ?? "5199";
mkdirSync(out, { recursive: true });
const themes = themeArg === "both" ? ["light", "dark"] : [themeArg];
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2 });
const failures = [];
for (const item of list.split(",")) {
  const [path, width] = item.split("@");
  const [c, s] = path.split("/");
  for (const theme of themes) {
    try {
      await page.goto(`http://localhost:${port}/?c=${c}&s=${s}&theme=${theme}${width ? `&w=${width}` : ""}`);
      const ready = await page.waitForSelector("#story[data-ready]", { timeout: 15000 });
      if ((await ready.getAttribute("data-ready")) !== "true") { failures.push(`${c}/${s}`); continue; }
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);
      await ready.screenshot({ path: `${out}/${c}--${s}--${theme}.png` });
    } catch (e) {
      failures.push(`${c}/${s} ${theme} (${String(e).split("\n")[0]})`);
    }
  }
}
await browser.close();
if (failures.length) console.error("missing:", failures.join(", "));
console.log("web shots:", out);
