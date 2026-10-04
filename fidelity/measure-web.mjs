/* Measures DOM element boxes and computed styles in a web story, for pinning down a deviation.
 * Usage: node fidelity/measure-web.mjs <Component/Story> <theme> <css selector> */
import { createRequire } from "node:module";
import { resolve } from "node:path";

const require = createRequire(resolve(import.meta.dirname, "../../horizon-ui/package.json"));
const { chromium } = require("playwright");
const [item, theme, selector] = process.argv.slice(2);
const port = process.env.FIDELITY_PORT ?? "5199";
const [c, s] = item.split("/");
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
await page.goto(`http://localhost:${port}/?c=${c}&s=${s}&theme=${theme}`);
await page.waitForSelector("#story[data-ready]");
await page.evaluate(() => document.fonts.ready);
const rows = await page.$$eval(selector, (els) =>
  els.map((el) => {
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    return {
      text: (el.textContent ?? "").trim().slice(0, 24),
      x: Math.round(r.x), y: Math.round(r.y), w: +r.width.toFixed(1), h: +r.height.toFixed(1),
      font: `${cs.fontFamily.split(",")[0]} ${cs.fontWeight} ${cs.fontSize}/${cs.lineHeight}`,
      pad: `${cs.paddingTop} ${cs.paddingRight} ${cs.paddingBottom} ${cs.paddingLeft}`,
      bg: cs.backgroundColor, bgi: cs.backgroundImage.slice(0, 80), shadow: cs.boxShadow.slice(0, 160), radius: cs.borderRadius,
    };
  }),
);
console.log(JSON.stringify(rows, null, 1));
await browser.close();
