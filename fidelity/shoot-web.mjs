/* Screenshots DOM HorizonUI preview stories (served by fidelity/web on :$FIDELITY_PORT, default 5199) at 2x.
 * Usage: node fidelity/shoot-web.mjs <outDir> <Component/Story[@width],...> [light|dark|both]
 * Writes <outDir>/<Component>--<Story>--<theme>.png. The shot mode comes from fidelity/stories.txt (an explicit
 * `@width` wins): by default the PNG is cropped to the shrink-wrapped story box; `@width` renders the box as a block of
 * that CSS width (width-filling components otherwise collapse to their narrowest size); `vp=WxH` shoots the whole
 * W x H viewport on the canvas (fixed, portalled overlays live outside the box). `DarkTheme` stories paint dark on
 * either page theme, so they are shot once, as `dark`. */
import { createRequire } from "node:module";
import { mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

const require = createRequire(resolve(import.meta.dirname, "../../horizon-ui/package.json"));
const { chromium } = require("playwright");

const [out, list, themeArg = "both"] = process.argv.slice(2);
const port = process.env.FIDELITY_PORT ?? "5199";
mkdirSync(out, { recursive: true });
const themes = themeArg === "both" ? ["light", "dark"] : [themeArg];
const rules = readFileSync(resolve(import.meta.dirname, "stories.txt"), "utf8")
  .split("\n")
  .map((line) => line.replace(/#.*/, "").trim().split(/\s+/))
  .filter((words) => words.length === 2);
const mode = (path) => rules.find(([pattern]) => pattern === path || (pattern.endsWith("/*") && path.startsWith(pattern.slice(0, -1))))?.[1];
const DEFAULT_VIEWPORT = { width: 1280, height: 900 };

// A failed shot is retried once: Chromium occasionally crashes on a heavy story (it has on ModelPicker/Open; then it
// is relaunched), and a loaded machine can miss the ready timeout.
let browser, page, crashed;
async function launch() {
  await browser?.close().catch(() => {});
  browser = await chromium.launch();
  page = await browser.newPage({ viewport: DEFAULT_VIEWPORT, deviceScaleFactor: 2 });
  crashed = false;
  page.on("crash", () => { crashed = true; });
}
async function shoot(url, file, vp) {
  await page.setViewportSize(vp ? { width: vp[0], height: vp[1] } : DEFAULT_VIEWPORT);
  await page.goto(url);
  const ready = await page.waitForSelector("#story[data-ready]", { timeout: 15000 });
  if ((await ready.getAttribute("data-ready")) !== "true") throw new Error("unknown story");
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(300);
  if (vp) {
    await page.evaluate(() => { document.documentElement.style.background = getComputedStyle(document.getElementById("story")).backgroundColor; });
    await page.screenshot({ path: file });
  } else {
    await ready.screenshot({ path: file });
  }
}

await launch();
const failures = [];
for (const item of list.split(",")) {
  const [path, explicitWidth] = item.split("@");
  const [c, s] = path.split("/");
  const rule = explicitWidth ? `@${explicitWidth}` : mode(path);
  const width = rule?.startsWith("@") ? rule.slice(1) : undefined;
  const vp = rule?.startsWith("vp=") ? rule.slice(3).split("x").map(Number) : undefined;
  for (const theme of s === "DarkTheme" ? ["dark"] : themes) {
    const url = `http://localhost:${port}/?c=${c}&s=${s}&theme=${theme}${width ? `&w=${width}` : ""}`;
    const file = `${out}/${c}--${s}--${theme}.png`;
    for (let attempt = 1; ; attempt++) {
      try {
        await shoot(url, file, vp);
        break;
      } catch (e) {
        if (crashed || !browser.isConnected() || page.isClosed()) await launch();
        if (attempt === 2) { failures.push(`${c}/${s} ${theme} (${String(e).split("\n")[0]})`); break; }
      }
    }
  }
}
await browser.close();
if (failures.length) console.error("missing:", failures.join(", "));
console.log("web shots:", out);
