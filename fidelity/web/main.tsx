/* Renders one HorizonUI (DOM) preview story for the fidelity check: ?c=<Component>&s=<Story>&theme=light|dark[&w=<px>].
 * Stories come from horizon-ui/.design-sync/previews/<Component>.tsx. The story box shrinks to fit its
 * content; `w` makes it a block of that width instead, for width-filling components (`w-full`, `flex-1`). */
import { createRoot } from "react-dom/client";
import { HorizonProvider } from "@horizonloop/ui";
import "./horizon-ui.css";

const stories = import.meta.glob("@previews/*.tsx", { eager: true }) as Record<string, Record<string, () => JSX.Element>>;
const q = new URLSearchParams(location.search);
const c = q.get("c") ?? "", s = q.get("s") ?? "", theme = (q.get("theme") ?? "light") as "light" | "dark";
const width = q.get("w") ? Number(q.get("w")) : undefined;
const box = width ? { display: "block", width } : { display: "inline-block" };
const mod = Object.entries(stories).find(([path]) => path.endsWith(`/${c}.tsx`))?.[1];
const Story = mod?.[s];
document.body.style.background = "transparent";
const root = createRoot(document.getElementById("root")!);
if (q.get("list")) {
  const all = Object.fromEntries(Object.entries(stories).map(([p, m]) => [p.split("/").pop()!.replace(".tsx", ""), Object.keys(m).filter((k) => typeof m[k] === "function")]));
  root.render(<pre id="list">{JSON.stringify(all)}</pre>);
} else {
  root.render(
    <HorizonProvider theme={theme} reducedMotion style={{ ...box, minWidth: 0 }}>
      <div id="story" data-ready={Story ? "true" : "error"} style={{ ...box, background: "var(--color-hz-canvas)" }}>
        {Story ? <Story /> : <pre>unknown story {c}/{s}</pre>}
      </div>
    </HorizonProvider>,
  );
}
