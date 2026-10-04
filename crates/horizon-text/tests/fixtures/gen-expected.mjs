// Regenerates `<fixture>.expected.json` from the web tokenizer (the source of truth for the web languages):
//   node crates/horizon-text/tests/fixtures/gen-expected.mjs
// Needs Node >= 23.6 (imports the web TypeScript directly) and the web repo beside this one.
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const web = join(here, "../../../../../horizon-ui/src/lib/highlight.ts");
const { highlight } = await import(web);
const LANG = { kt: "kotlin", ts: "typescript", tsx: "tsx", js: "javascript", py: "python", go: "go", rs: "rust", json: "json", sh: "bash", diff: "diff" };

for (const file of readdirSync(here)) {
  const [name, ext] = file.split(".");
  const lang = LANG[ext];
  if (!lang || file.includes("expected")) continue;
  const code = readFileSync(join(here, file), "utf8");
  const lines = highlight(code, lang).map((line) => ({
    ...(line.diff ? { diff: line.diff } : {}),
    tokens: line.tokens.map((t) => [t.kind ?? "plain", t.text]),
  }));
  writeFileSync(join(here, `${name}.expected.json`), JSON.stringify({ language: lang, lines }, null, 0).replace(/\},\{/g, "},\n{") + "\n");
  console.log(file, lang, lines.length);
}
