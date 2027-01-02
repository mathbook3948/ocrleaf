import { t } from "./i18n";
import type { Locale } from "./i18n";

export interface Rect {
  readonly x0: number;
  readonly y0: number;
  readonly x1: number;
  readonly y1: number;
}

export interface Word {
  readonly text: string;
  readonly bounds: Rect;
  readonly confidence: number;
}

export interface Line {
  readonly text: string;
  readonly bounds: Rect;
  readonly words: readonly Word[];
}

export interface Rule {
  readonly x0: number;
  readonly y0: number;
  readonly x1: number;
  readonly y1: number;
}

export interface Table {
  readonly bounds: Rect;
  readonly lines: readonly number[];
  readonly rows: readonly (readonly string[])[];
}

export interface OcrPage {
  readonly lines: readonly Line[];
  readonly rules: readonly Rule[];
  readonly tables: readonly Table[];
  readonly rotation: number;
  readonly skew: number;
  readonly plainText: string;
  readonly markdown: string;
}

export interface OcrOptions {
  readonly dpi: number | null;
  readonly languageModel: boolean;
  readonly minConfidence: number;
}

export type WorkerStage = "loading_engine" | "recognizing";

export type WorkerRequest = {
  readonly kind: "run";
  readonly jobId: number;
  readonly locale: Locale;
  readonly width: number;
  readonly height: number;
  readonly pixels: ArrayBuffer;
  readonly options: OcrOptions;
};

export type WorkerResponse =
  | { readonly kind: "engine_ready" }
  | {
      readonly kind: "stage";
      readonly jobId: number;
      readonly stage: WorkerStage;
      readonly loadedBytes?: number;
      readonly totalBytes?: number;
    }
  | { readonly kind: "done"; readonly jobId: number; readonly elapsedMs: number; readonly page: OcrPage }
  | { readonly kind: "error"; readonly jobId: number; readonly message: string };

export type OutputMode = "plain" | "markdown";
export type MobileTab = "original" | "overlay" | "text";

export interface OverlayLayers {
  readonly words: boolean;
  readonly lines: boolean;
  readonly tables: boolean;
  readonly rules: boolean;
}

export interface LoadedImage {
  readonly name: string;
  readonly previewUrl: string;
  readonly originalWidth: number;
  readonly originalHeight: number;
  readonly width: number;
  readonly height: number;
  readonly downscaled: boolean;
  readonly gray: Uint8Array;
}

export type AppStatus =
  | { readonly kind: "idle" }
  | { readonly kind: "decoding"; readonly name: string }
  | {
      readonly kind: "running";
      readonly image: LoadedImage;
      readonly stage: WorkerStage;
      readonly startedAt: number;
      readonly loadedBytes: number;
      readonly totalBytes: number;
    }
  | { readonly kind: "done"; readonly image: LoadedImage; readonly page: OcrPage; readonly elapsedMs: number }
  | { readonly kind: "error"; readonly image: LoadedImage | null; readonly message: string };

export type EngineState = "idle" | "loading" | "ready" | "error";

export function optionsEqual(a: OcrOptions, b: OcrOptions): boolean {
  return (
    a.dpi === b.dpi &&
    a.languageModel === b.languageModel &&
    Math.abs(a.minConfidence - b.minConfidence) < 0.001
  );
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function isRect(value: unknown): value is Rect {
  if (!isRecord(value)) {
    return false;
  }
  return (
    isFiniteNumber(value["x0"]) &&
    isFiniteNumber(value["y0"]) &&
    isFiniteNumber(value["x1"]) &&
    isFiniteNumber(value["y1"])
  );
}

function parseWord(value: unknown): Word | null {
  if (!isRecord(value)) {
    return null;
  }
  const text = value["text"];
  const bounds = value["bounds"];
  const confidence = value["confidence"];
  if (typeof text !== "string" || !isRect(bounds) || !isFiniteNumber(confidence)) {
    return null;
  }
  return { text, bounds, confidence };
}

function parseLine(value: unknown): Line | null {
  if (!isRecord(value)) {
    return null;
  }
  const text = value["text"];
  const bounds = value["bounds"];
  const rawWords = value["words"];
  if (typeof text !== "string" || !isRect(bounds) || !Array.isArray(rawWords)) {
    return null;
  }
  const words: Word[] = [];
  for (const item of rawWords) {
    const word = parseWord(item);
    if (word === null) {
      return null;
    }
    words.push(word);
  }
  return { text, bounds, words };
}

function parseRule(value: unknown): Rule | null {
  if (!isRecord(value)) {
    return null;
  }
  const x0 = value["x0"];
  const y0 = value["y0"];
  const x1 = value["x1"];
  const y1 = value["y1"];
  if (
    !isFiniteNumber(x0) ||
    !isFiniteNumber(y0) ||
    !isFiniteNumber(x1) ||
    !isFiniteNumber(y1)
  ) {
    return null;
  }
  return { x0, y0, x1, y1 };
}

function parseTable(value: unknown): Table | null {
  if (!isRecord(value)) {
    return null;
  }
  const bounds = value["bounds"];
  const rawLines = value["lines"];
  const rawRows = value["rows"];
  if (!isRect(bounds) || !Array.isArray(rawLines) || !Array.isArray(rawRows)) {
    return null;
  }
  const lines: number[] = [];
  for (const item of rawLines) {
    if (!isFiniteNumber(item)) {
      return null;
    }
    lines.push(item);
  }
  const rows: string[][] = [];
  for (const rawRow of rawRows) {
    if (!Array.isArray(rawRow)) {
      return null;
    }
    const row: string[] = [];
    for (const cell of rawRow) {
      if (typeof cell !== "string") {
        return null;
      }
      row.push(cell);
    }
    rows.push(row);
  }
  return { bounds, lines, rows };
}

export function parseOcrPage(input: unknown): OcrPage {
  if (!isRecord(input)) {
    throw new Error(t("ocrResponseFormat"));
  }
  const rawLines = input["lines"];
  const rawRules = input["rules"];
  const rawTables = input["tables"];
  const rotation = input["rotation"];
  const skew = input["skew"];
  const plainText = input["plain_text"];
  const markdown = input["markdown"];
  if (
    !Array.isArray(rawLines) ||
    !Array.isArray(rawRules) ||
    !Array.isArray(rawTables) ||
    !isFiniteNumber(rotation) ||
    !isFiniteNumber(skew) ||
    typeof plainText !== "string" ||
    typeof markdown !== "string"
  ) {
    throw new Error(t("ocrResponseFields"));
  }
  const lines: Line[] = [];
  for (const item of rawLines) {
    const line = parseLine(item);
    if (line === null) {
      throw new Error(t("lineDataFormat"));
    }
    lines.push(line);
  }
  const rules: Rule[] = [];
  for (const item of rawRules) {
    const rule = parseRule(item);
    if (rule === null) {
      throw new Error(t("rulesDataFormat"));
    }
    rules.push(rule);
  }
  const tables: Table[] = [];
  for (const item of rawTables) {
    const table = parseTable(item);
    if (table === null) {
      throw new Error(t("tableDataFormat"));
    }
    tables.push(table);
  }
  return {
    lines,
    rules,
    tables,
    rotation,
    skew,
    plainText,
    markdown,
  };
}

export function isOcrPage(value: unknown): value is OcrPage {
  if (!isRecord(value)) {
    return false;
  }
  const rawLines = value["lines"];
  const rawRules = value["rules"];
  const rawTables = value["tables"];
  const rotation = value["rotation"];
  const skew = value["skew"];
  const plainText = value["plainText"];
  const markdown = value["markdown"];
  if (
    !Array.isArray(rawLines) ||
    !Array.isArray(rawRules) ||
    !Array.isArray(rawTables) ||
    !isFiniteNumber(rotation) ||
    !isFiniteNumber(skew) ||
    typeof plainText !== "string" ||
    typeof markdown !== "string"
  ) {
    return false;
  }
  return (
    rawLines.every((item) => parseLine(item) !== null) &&
    rawRules.every((item) => parseRule(item) !== null) &&
    rawTables.every((item) => parseTable(item) !== null)
  );
}

export function isWorkerResponse(value: unknown): value is WorkerResponse {
  if (!isRecord(value)) {
    return false;
  }
  const kind = value["kind"];
  if (kind === "engine_ready") {
    return true;
  }
  if (kind === "stage") {
    const stage = value["stage"];
    const loadedOk = value["loadedBytes"] === undefined || isFiniteNumber(value["loadedBytes"]);
    const totalOk = value["totalBytes"] === undefined || isFiniteNumber(value["totalBytes"]);
    return isFiniteNumber(value["jobId"]) && (stage === "loading_engine" || stage === "recognizing") && loadedOk && totalOk;
  }
  if (kind === "done") {
    return isFiniteNumber(value["jobId"]) && isFiniteNumber(value["elapsedMs"]) && isOcrPage(value["page"]);
  }
  if (kind === "error") {
    return isFiniteNumber(value["jobId"]) && typeof value["message"] === "string";
  }
  return false;
}
