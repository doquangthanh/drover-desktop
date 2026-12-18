// Bundles the main process and the two preloads (UI, Browser-tab page) into dist/ (CommonJS: a sandboxed preload cannot load ES modules).
import { build } from "esbuild";

const common = { bundle: true, platform: "node", format: "cjs", target: "node22", external: ["electron"], logLevel: "info" };
await build({ ...common, loader: { ".picker.js": "text" }, entryPoints: ["src/main.ts"], outfile: "dist/main.cjs" });
await build({ ...common, entryPoints: ["src/preload-ui.ts"], outfile: "dist/preload-ui.cjs" });
await build({ ...common, entryPoints: ["src/preload-page.ts"], outfile: "dist/preload-page.cjs" });
