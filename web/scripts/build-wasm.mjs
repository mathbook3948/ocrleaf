import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const webDir = path.resolve(scriptDir, "..");
const repoRoot = path.resolve(webDir, "..");
const outDir = path.join(webDir, "src", "wasm");
const wasmPath = path.join(
  repoRoot,
  "target",
  "wasm32-unknown-unknown",
  "release",
  "ocrleaf_wasm.wasm",
);

function run(command, args, cwd) {
  const result = spawnSync(command, args, {
    cwd,
    stdio: "inherit",
  });
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
}

mkdirSync(outDir, { recursive: true });

run(
  "cargo",
  [
    "build",
    "--package",
    "ocrleaf-wasm",
    "--target",
    "wasm32-unknown-unknown",
    "--release",
    "--locked",
  ],
  repoRoot,
);

run(
  "wasm-bindgen",
  [
    "--target",
    "web",
    "--out-dir",
    outDir,
    "--out-name",
    "ocrleaf_wasm",
    wasmPath,
  ],
  repoRoot,
);
