import { setWorkerLocale, t } from "./i18n";
import wasmUrl from "./wasm/ocrleaf_wasm_bg.wasm?url";
import { parseOcrPage } from "./types";
import type { WorkerRequest, WorkerResponse } from "./types";

interface WasmModule {
  default: (options?: { module_or_path: ArrayBuffer | URL | string }) => Promise<unknown>;
  read_gray_json: (
    width: number,
    height: number,
    dpi: number | undefined,
    pixels: Uint8Array,
    languageModel: boolean,
    minConfidence: number,
  ) => string;
}

const ESTIMATED_WASM_BYTES = 16_425_348;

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

async function fetchWasmWithProgress(jobId: number): Promise<ArrayBuffer> {
  const response = await fetch(wasmUrl);
  if (!response.ok) {
    throw new Error(t("engineDownloadFailed", { status: response.status }));
  }
  const headerLength = Number(response.headers.get("content-length") ?? 0);
  const totalBytes = Number.isFinite(headerLength) && headerLength > 0 ? headerLength : ESTIMATED_WASM_BYTES;
  if (response.body === null) {
    const buffer = await response.arrayBuffer();
    post({ kind: "stage", jobId, stage: "loading_engine", loadedBytes: buffer.byteLength, totalBytes: buffer.byteLength });
    return buffer;
  }
  const reader = response.body.getReader();
  const chunks: Uint8Array[] = [];
  let loadedBytes = 0;
  let lastReport = 0;
  while (true) {
    const { done, value } = await reader.read();
    if (done) {
      break;
    }
    if (value !== undefined) {
      chunks.push(value);
      loadedBytes += value.byteLength;
      const now = performance.now();
      if (now - lastReport >= 80) {
        lastReport = now;
        post({ kind: "stage", jobId, stage: "loading_engine", loadedBytes, totalBytes });
      }
    }
  }
  post({ kind: "stage", jobId, stage: "loading_engine", loadedBytes, totalBytes: Math.max(totalBytes, loadedBytes) });
  const merged = new Uint8Array(loadedBytes);
  let offset = 0;
  for (const chunk of chunks) {
    merged.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return merged.buffer;
}

async function ensureEngine(jobId: number): Promise<WasmModule> {
  if (cachedModule === null) {
    cachedModule = (async () => {
      const mod: unknown = await import("./wasm/ocrleaf_wasm.js");
      if (!isWasmModule(mod)) {
        throw new Error(t("engineModuleBad"));
      }
      const bytes = await fetchWasmWithProgress(jobId);
      await mod.default({ module_or_path: bytes });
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
    "locale" in value &&
    (value.locale === "ko" || value.locale === "en") &&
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

  const { jobId, locale, width, height, pixels, options } = data;
  setWorkerLocale(locale);
  try {
    if (cachedModule === null) {
      post({ kind: "stage", jobId, stage: "loading_engine", loadedBytes: 0, totalBytes: ESTIMATED_WASM_BYTES });
    }
    const engine = await ensureEngine(jobId);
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
