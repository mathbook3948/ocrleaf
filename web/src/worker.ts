import { parseOcrPage } from "./types";
import type { WorkerRequest, WorkerResponse } from "./types";

interface WasmModule {
  default: (moduleOrPath?: unknown) => Promise<unknown>;
  read_gray_json: (
    width: number,
    height: number,
    dpi: number | undefined,
    pixels: Uint8Array,
    languageModel: boolean,
    minConfidence: number,
  ) => string;
}

let cachedModule: Promise<WasmModule> | null = null;

function isWasmModule(value: unknown): value is WasmModule {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  return (
    "default" in value &&
    typeof value.default === "function" &&
    "read_gray_json" in value &&
    typeof value.read_gray_json === "function"
  );
}

function post(message: WorkerResponse): void {
  self.postMessage(message);
}

async function ensureEngine(): Promise<WasmModule> {
  if (cachedModule === null) {
    cachedModule = (async () => {
      const mod: unknown = await import("./wasm/ocrleaf_wasm.js");
      if (!isWasmModule(mod)) {
        throw new Error("WASM 모듈 인터페이스가 올바르지 않습니다.");
      }
      await mod.default();
      post({ kind: "engine_ready" });
      return mod;
    })().catch((err: unknown) => {
      cachedModule = null;
      throw err;
    });
  }
  return cachedModule;
}

function isWorkerRequest(value: unknown): value is WorkerRequest {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  return (
    "kind" in value &&
    value.kind === "run" &&
    "jobId" in value &&
    typeof value.jobId === "number" &&
    "width" in value &&
    typeof value.width === "number" &&
    "height" in value &&
    typeof value.height === "number" &&
    "pixels" in value &&
    value.pixels instanceof ArrayBuffer &&
    "options" in value &&
    typeof value.options === "object" &&
    value.options !== null
  );
}

self.onmessage = async (event: MessageEvent<unknown>) => {
  const data = event.data;
  if (!isWorkerRequest(data)) {
    return;
  }

  const { jobId, width, height, pixels, options } = data;
  try {
    post({ kind: "stage", jobId, stage: "loading_engine" });
    const engine = await ensureEngine();
    post({ kind: "stage", jobId, stage: "recognizing" });
    const started = performance.now();
    const gray = new Uint8Array(pixels);
    const raw = engine.read_gray_json(
      width,
      height,
      options.dpi ?? undefined,
      gray,
      options.languageModel,
      options.minConfidence,
    );
    const elapsedMs = performance.now() - started;
    const parsed: unknown = JSON.parse(raw);
    const page = parseOcrPage(parsed);
    post({ kind: "done", jobId, elapsedMs, page });
  } catch (err: unknown) {
    const message = err instanceof Error ? err.message : String(err);
    post({ kind: "error", jobId, message });
  }
};
