import { readFileSync } from "node:fs";
import { defineConfig } from "vite";

function crateVersion(): string {
  const manifest = readFileSync(new URL("../crates/ocrleaf/Cargo.toml", import.meta.url), "utf8");
  const version = /^version = "([^"]+)"$/m.exec(manifest)?.[1];
  if (version === undefined) {
    throw new Error("crates/ocrleaf/Cargo.toml has no version");
  }
  return version;
}

export default defineConfig({
  plugins: [
    {
      name: "crate-version",
      transformIndexHtml: (html) => html.replaceAll("%OCRLEAF_VERSION%", crateVersion()),
    },
  ],
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
    assetsInlineLimit: 0,
  },
  worker: {
    format: "es",
  },
});
