/* Serves single HorizonUI (DOM) preview stories for the fidelity check. Every dependency (React, Radix, the plugin)
 * resolves from the DOM repo, so this folder needs no install of its own (that is also why there is no
 * `import { defineConfig } from "vite"`: this repo has no node_modules for a bare `vite` import to resolve from). */
import react from "../../../horizon-ui/node_modules/@vitejs/plugin-react/dist/index.js";
import { resolve } from "node:path";

const HERE = import.meta.dirname;
const DOM = resolve(HERE, "../../../horizon-ui");
const mod = (name: string) => resolve(DOM, "node_modules", name);

export default {
  root: HERE,
  plugins: [react()],
  resolve: {
    alias: [
      { find: "@horizonloop/ui", replacement: resolve(DOM, "src/index.ts") },
      { find: "@previews", replacement: resolve(DOM, ".design-sync/previews") },
      { find: /^react-dom(\/.*)?$/, replacement: `${mod("react-dom")}$1` },
      { find: /^react(\/.*)?$/, replacement: `${mod("react")}$1` },
    ],
    dedupe: ["react", "react-dom"],
  },
  optimizeDeps: { include: [] },
  server: { port: Number(process.env.FIDELITY_PORT ?? 5199), strictPort: true, fs: { allow: [DOM, HERE] } },
};
