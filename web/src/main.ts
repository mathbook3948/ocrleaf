import "./style.css";
import { decodeImageBlob } from "./image";
import { buildOverlaySvg, renderOutputPane } from "./render";
import { SAMPLES } from "./samples";
import { isWorkerResponse, optionsEqual } from "./types";
import type {
  AppStatus,
  EngineState,
  LoadedImage,
  MobileTab,
  OcrOptions,
  OcrPage,
  OutputMode,
  OverlayLayers,
  WorkerRequest,
} from "./types";

const DOT_SEP = " \u00b7 ";
const TIMES = "\u00d7";

function getElement<T extends HTMLElement>(id: string, ctor: new () => T): T {
  const el = document.getElementById(id);
  if (el === null || !(el instanceof ctor)) {
    throw new Error(`필수 요소를 찾을 수 없습니다: ${id}`);
  }
  return el;
}

function getSvgElement(id: string): SVGSVGElement {
  const el = document.getElementById(id);
  if (!(el instanceof SVGSVGElement)) {
    throw new Error(`필수 SVG 요소를 찾을 수 없습니다: ${id}`);
  }
  return el;
}

const elApp = getElement("app", HTMLDivElement);
const elStatusIndicator = getElement("status-indicator", HTMLSpanElement);
const elStatusLabel = getElement("status-label", HTMLSpanElement);
const elBtnCancel = getElement("btn-cancel", HTMLButtonElement);
const elBtnNewImage = getElement("btn-new-image", HTMLButtonElement);
const elMobileFileRow = getElement("mobile-file-row", HTMLDivElement);
const elMobileFileName = getElement("mobile-file-name", HTMLSpanElement);
const elBtnOpenSheet = getElement("btn-open-sheet", HTMLButtonElement);

const elEmptyView = getElement("empty-view", HTMLElement);
const elWorkspaceView = getElement("workspace-view", HTMLElement);
const elDropzone = getElement("dropzone", HTMLDivElement);
const elFileInput = getElement("file-input", HTMLInputElement);
const elSampleList = getElement("sample-list", HTMLDivElement);
const elEmptyError = getElement("empty-error", HTMLParagraphElement);

const elFileName = getElement("file-name", HTMLSpanElement);
const elMetaSummary = getElement("meta-summary", HTMLSpanElement);
const elOptDpi = getElement("opt-dpi", HTMLSelectElement);
const elOptLm = getElement("opt-lm", HTMLInputElement);
const elOptConf = getElement("opt-conf", HTMLInputElement);
const elOptConfVal = getElement("opt-conf-val", HTMLSpanElement);
const elBtnRerun = getElement("btn-rerun", HTMLButtonElement);

const elNoticeBar = getElement("notice-bar", HTMLDivElement);
const elErrorBar = getElement("error-bar", HTMLDivElement);
const elProgressBar = getElement("progress-bar", HTMLDivElement);
const elProgressSpinner = getElement("progress-spinner", HTMLSpanElement);
const elProgressText = getElement("progress-text", HTMLSpanElement);
const elProgressTrack = getElement("progress-track", HTMLDivElement);
const elProgressFill = getElement("progress-fill", HTMLDivElement);

const elSplitPanes = getElement("split-panes", HTMLDivElement);
const elLayerWords = getElement("layer-words", HTMLButtonElement);
const elLayerLines = getElement("layer-lines", HTMLButtonElement);
const elLayerTables = getElement("layer-tables", HTMLButtonElement);
const elLayerRules = getElement("layer-rules", HTMLButtonElement);
const elZoomOut = getElement("zoom-out", HTMLButtonElement);
const elZoomFit = getElement("zoom-fit", HTMLButtonElement);
const elZoomIn = getElement("zoom-in", HTMLButtonElement);
const elImageStage = getElement("image-stage", HTMLDivElement);
const elPreviewImg = getElement("preview-img", HTMLImageElement);
const elOverlaySvg = getSvgElement("overlay-svg");
const elSelectedInfo = getElement("selected-info", HTMLSpanElement);

const elTabPlain = getElement("tab-plain", HTMLButtonElement);
const elTabMarkdown = getElement("tab-markdown", HTMLButtonElement);
const elBtnCopy = getElement("btn-copy", HTMLButtonElement);
const elBtnCopyLabel = getElement("btn-copy-label", HTMLSpanElement);
const elCopyIcon = getSvgElement("copy-icon");
const elCopyCheckIcon = getSvgElement("copy-check-icon");
const elBtnDownload = getElement("btn-download", HTMLButtonElement);
const elPlainOutput = getElement("plain-output", HTMLDivElement);
const elMarkdownOutput = getElement("markdown-output", HTMLDivElement);

const elSheetBackdrop = getElement("sheet-backdrop", HTMLDivElement);
const elOptionsSheet = getElement("options-sheet", HTMLDivElement);
const elBtnCloseSheet = getElement("btn-close-sheet", HTMLButtonElement);
const elSheetDpi = getElement("sheet-dpi", HTMLSelectElement);
const elSheetLm = getElement("sheet-lm", HTMLInputElement);
const elSheetConf = getElement("sheet-conf", HTMLInputElement);
const elSheetConfVal = getElement("sheet-conf-val", HTMLSpanElement);
const elBtnSheetApply = getElement("btn-sheet-apply", HTMLButtonElement);
const elToast = getElement("toast", HTMLDivElement);

let status: AppStatus = { kind: "idle" };
let engineState: EngineState = "idle";
let outputMode: OutputMode = "plain";
let mobileTab: MobileTab = "overlay";
let zoomScale: number | null = null;
let hoveredKey: string | null = null;
let lockedKey: string | null = null;
let activeWorker: Worker | null = null;
let nextJobId = 1;
let activeJobId: number | null = null;
let currentImage: LoadedImage | null = null;
let currentPage: OcrPage | null = null;
let lastRunOptions: OcrOptions | null = null;
let timerHandle: number | null = null;
let toastTimer: number | null = null;

let layers: OverlayLayers = {
  words: true,
  lines: false,
  tables: true,
  rules: false,
};

function showToast(message: string): void {
  if (toastTimer !== null) {
    window.clearTimeout(toastTimer);
    toastTimer = null;
  }
  elToast.textContent = message;
  elToast.hidden = false;
  toastTimer = window.setTimeout(() => {
    elToast.hidden = true;
    toastTimer = null;
  }, 1800);
}

function readOptions(): OcrOptions {
  const dpiRaw = elOptDpi.value;
  const dpi = dpiRaw === "auto" ? null : Number(dpiRaw);
  const conf = Number(elOptConf.value);
  return {
    dpi: dpi !== null && Number.isFinite(dpi) ? dpi : null,
    languageModel: elOptLm.checked,
    minConfidence: Number.isFinite(conf) ? conf : 0.2,
  };
}

function updateRangeFill(input: HTMLInputElement): void {
  const min = Number(input.min || "0");
  const max = Number(input.max || "1");
  const val = Number(input.value);
  const pct = max > min ? Math.min(100, Math.max(0, ((val - min) / (max - min)) * 100)) : 0;
  input.style.setProperty("--range-pct", `${pct}%`);
}

function syncOptionsUi(): void {
  const conf = Number(elOptConf.value);
  const confText = Number.isFinite(conf) ? conf.toFixed(2) : "0.20";
  elOptConfVal.textContent = confText;
  elSheetDpi.value = elOptDpi.value;
  elSheetLm.checked = elOptLm.checked;
  elSheetConf.value = elOptConf.value;
  elSheetConfVal.textContent = confText;
  updateRangeFill(elOptConf);
  updateRangeFill(elSheetConf);
  updateRerunEmphasis();
}

function updateRerunEmphasis(): void {
  const isDirty = lastRunOptions !== null && !optionsEqual(readOptions(), lastRunOptions);
  elBtnRerun.classList.toggle("btn-primary", isDirty);
  elBtnRerun.classList.toggle("btn-secondary", !isDirty);
  elBtnSheetApply.classList.toggle("btn-primary", isDirty);
  elBtnSheetApply.classList.toggle("btn-secondary", !isDirty);
}

function updateStatusIndicator(): void {
  if (engineState === "loading") {
    elStatusIndicator.hidden = false;
    elStatusIndicator.dataset["state"] = "loading";
    elStatusLabel.textContent = "엔진 준비 중";
    return;
  }
  if (engineState === "error" || status.kind === "error") {
    elStatusIndicator.hidden = false;
    elStatusIndicator.dataset["state"] = "error";
    elStatusLabel.textContent = "오류";
    return;
  }
  elStatusIndicator.hidden = true;
  elStatusLabel.textContent = "";
}

function stopTimer(): void {
  if (timerHandle !== null) {
    window.clearInterval(timerHandle);
    timerHandle = null;
  }
}

function formatMiB(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(1);
}

function renderProgress(): void {
  if (status.kind !== "running") {
    elProgressBar.hidden = true;
    return;
  }
  const elapsedMs = performance.now() - status.startedAt;
  if (elapsedMs < 1000) {
    elProgressBar.hidden = true;
    return;
  }
  elProgressBar.hidden = false;
  const showBar = elapsedMs >= 3000;
  elProgressSpinner.hidden = showBar;
  elProgressTrack.hidden = !showBar;

  if (status.stage === "loading_engine") {
    if (status.totalBytes > 0 && status.loadedBytes > 0) {
      const ratio = Math.min(1, status.loadedBytes / status.totalBytes);
      elProgressText.textContent = `엔진 내려받는 중 ${formatMiB(status.loadedBytes)}/${formatMiB(status.totalBytes)} MiB`;
      elProgressFill.style.width = `${Math.max(4, Math.round(ratio * 100))}%`;
    } else {
      elProgressText.textContent = "엔진 내려받는 중";
      elProgressFill.style.width = "12%";
    }
    return;
  }

  elProgressText.textContent = `문서 분석 중 ${(elapsedMs / 1000).toFixed(1)}s`;
  const ramp = Math.min(92, 35 + Math.round((elapsedMs / 12000) * 55));
  elProgressFill.style.width = `${ramp}%`;
}

function ensureWorker(): Worker {
  if (activeWorker !== null) {
    return activeWorker;
  }
  const worker = new Worker(new URL("./worker.ts", import.meta.url), {
    type: "module",
  });
  worker.onmessage = (event: MessageEvent<unknown>) => {
    const data = event.data;
    if (!isWorkerResponse(data)) {
      return;
    }
    if (data.kind === "engine_ready") {
      engineState = "ready";
      updateStatusIndicator();
      return;
    }
    if (activeJobId === null || data.jobId !== activeJobId) {
      return;
    }
    if (data.kind === "stage") {
      if (data.stage === "loading_engine" && engineState !== "ready") {
        engineState = "loading";
        updateStatusIndicator();
      }
      if (status.kind === "running") {
        status = {
          ...status,
          stage: data.stage,
          loadedBytes: data.loadedBytes ?? status.loadedBytes,
          totalBytes: data.totalBytes ?? status.totalBytes,
        };
        renderProgress();
      }
      return;
    }
    if (data.kind === "done") {
      stopTimer();
      activeJobId = null;
      const image = currentImage;
      if (image === null) {
        return;
      }
      currentPage = data.page;
      status = { kind: "done", image, page: data.page, elapsedMs: data.elapsedMs };
      renderAll();
      return;
    }
    if (data.kind === "error") {
      stopTimer();
      activeJobId = null;
      if (engineState === "loading") {
        engineState = "error";
      }
      status = { kind: "error", image: currentImage, message: data.message };
      renderAll();
    }
  };
  worker.onerror = (event) => {
    stopTimer();
    activeJobId = null;
    engineState = "error";
    const message = event.message || "Worker 실행 중 오류가 발생했습니다.";
    status = { kind: "error", image: currentImage, message };
    terminateWorker();
    renderAll();
  };
  activeWorker = worker;
  return worker;
}

function terminateWorker(): void {
  if (activeWorker !== null) {
    activeWorker.terminate();
    activeWorker = null;
  }
  if (engineState === "loading") {
    engineState = "idle";
  }
  updateStatusIndicator();
}

function revokePreviousImage(next: LoadedImage | null): void {
  if (currentImage !== null && currentImage !== next) {
    URL.revokeObjectURL(currentImage.previewUrl);
  }
  currentImage = next;
}

function applyZoom(): void {
  if (currentImage === null || zoomScale === null) {
    elImageStage.style.width = "100%";
    elImageStage.style.maxWidth = "100%";
    elZoomFit.textContent = "맞춤";
    return;
  }
  const px = Math.round(currentImage.width * zoomScale);
  elImageStage.style.width = `${px}px`;
  elImageStage.style.maxWidth = "none";
  elZoomFit.textContent = `${Math.round(zoomScale * 100)}%`;
}

function applyHighlight(): void {
  const activeKey = hoveredKey ?? lockedKey;
  const boxes = elOverlaySvg.querySelectorAll<SVGRectElement>("rect[data-key]");
  boxes.forEach((box) => {
    box.classList.toggle("active", activeKey !== null && box.dataset["key"] === activeKey);
  });
  const chips = elPlainOutput.querySelectorAll<HTMLSpanElement>("span[data-key]");
  chips.forEach((chip) => {
    chip.classList.toggle("active", activeKey !== null && chip.dataset["key"] === activeKey);
  });

  if (activeKey === null || currentPage === null) {
    elSelectedInfo.textContent = "";
    return;
  }
  const parts = activeKey.split(":");
  const lineIndex = Number(parts[0]);
  const wordIndex = Number(parts[1]);
  const line = currentPage.lines[lineIndex];
  const word = line?.words[wordIndex];
  if (word !== undefined) {
    elSelectedInfo.textContent = `${word.text} ${Math.round(word.confidence * 100)}%`;
  } else {
    elSelectedInfo.textContent = "";
  }
}

function scrollToWordInOutput(key: string): void {
  const chip = elPlainOutput.querySelector<HTMLSpanElement>(`span[data-key="${key}"]`);
  if (chip !== null) {
    chip.scrollIntoView({ block: "nearest" });
  }
}

function scrollToBoxInOverlay(key: string): void {
  const box = elOverlaySvg.querySelector<SVGRectElement>(`rect[data-key="${key}"]`);
  if (box !== null) {
    box.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}

const highlightCallbacks = {
  onHoverWord(key: string | null): void {
    hoveredKey = key;
    applyHighlight();
  },
  onClickWord(key: string): void {
    lockedKey = lockedKey === key ? null : key;
    applyHighlight();
    if (lockedKey !== null) {
      if (outputMode !== "plain") {
        setOutputMode("plain");
      }
      scrollToWordInOutput(lockedKey);
      scrollToBoxInOverlay(lockedKey);
    }
  },
};

function syncLayerButtons(): void {
  elLayerWords.setAttribute("aria-pressed", String(layers.words));
  elLayerLines.setAttribute("aria-pressed", String(layers.lines));
  elLayerTables.setAttribute("aria-pressed", String(layers.tables));
  elLayerRules.setAttribute("aria-pressed", String(layers.rules));
}

function renderOverlay(): void {
  syncLayerButtons();
  if (currentImage === null || currentPage === null) {
    elOverlaySvg.replaceChildren();
    return;
  }
  elOverlaySvg.style.display = mobileTab === "original" ? "none" : "block";
  buildOverlaySvg(
    elOverlaySvg,
    currentPage,
    currentImage.width,
    currentImage.height,
    layers,
    highlightCallbacks,
  );
  applyHighlight();
}

function setOutputMode(mode: OutputMode): void {
  outputMode = mode;
  elTabPlain.classList.toggle("active", mode === "plain");
  elTabPlain.setAttribute("aria-selected", String(mode === "plain"));
  elTabMarkdown.classList.toggle("active", mode === "markdown");
  elTabMarkdown.setAttribute("aria-selected", String(mode === "markdown"));
  elPlainOutput.hidden = mode !== "plain";
  elMarkdownOutput.hidden = mode !== "markdown";
}

function setMobileTab(tab: MobileTab): void {
  mobileTab = tab;
  elSplitPanes.dataset["mobileTab"] = tab;
  document.querySelectorAll<HTMLButtonElement>("[data-mobile-tab]").forEach((btn) => {
    const active = btn.dataset["mobileTab"] === tab;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
  elOverlaySvg.style.display = tab === "original" ? "none" : "block";
}

function renderMeta(image: LoadedImage): void {
  elFileName.textContent = image.name;
  elMobileFileName.textContent = image.name;
  const parts: string[] = [`${image.width}${TIMES}${image.height}`];
  if (status.kind === "done") {
    const wordCount = status.page.lines.reduce((sum, line) => sum + line.words.length, 0);
    parts.push(`${status.page.lines.length}줄`);
    parts.push(`${wordCount}단어`);
    if (status.page.tables.length > 0) {
      parts.push(`표 ${status.page.tables.length}개`);
    }
    if (status.page.rotation !== 0) {
      parts.push(`회전 ${status.page.rotation}°`);
    }
    if (Math.abs(status.page.skew) >= 0.1) {
      parts.push(`기울기 ${status.page.skew.toFixed(1)}°`);
    }
    parts.push(`${(status.elapsedMs / 1000).toFixed(2)}s`);
  }
  elMetaSummary.textContent = parts.join(DOT_SEP);

  if (image.downscaled) {
    elNoticeBar.hidden = false;
    elNoticeBar.textContent = `원본 ${image.originalWidth}${TIMES}${image.originalHeight}을 ${image.width}${TIMES}${image.height}으로 축소했습니다.`;
  } else {
    elNoticeBar.hidden = true;
    elNoticeBar.textContent = "";
  }
}

function openOptionsSheet(): void {
  elSheetBackdrop.hidden = false;
  elOptionsSheet.hidden = false;
  elSheetBackdrop.classList.add("open");
  elOptionsSheet.classList.add("open");
  elSheetDpi.focus();
}

function closeOptionsSheet(): void {
  elSheetBackdrop.classList.remove("open");
  elOptionsSheet.classList.remove("open");
  elSheetBackdrop.hidden = true;
  elOptionsSheet.hidden = true;
}

function renderAll(): void {
  const showWorkspace =
    status.kind === "running" || status.kind === "done" || (status.kind === "error" && status.image !== null);
  elApp.dataset["view"] = showWorkspace ? "workspace" : "empty";
  elEmptyView.hidden = showWorkspace;
  elWorkspaceView.hidden = !showWorkspace;
  elBtnNewImage.hidden = !showWorkspace;
  elMobileFileRow.hidden = !showWorkspace;

  updateStatusIndicator();
  updateRerunEmphasis();

  if (!showWorkspace) {
    closeOptionsSheet();
    elBtnCancel.hidden = true;
    elEmptyError.hidden = status.kind !== "error";
    elEmptyError.textContent = status.kind === "error" ? status.message : "";
    return;
  }

  const image = currentImage;
  if (image !== null) {
    if (elPreviewImg.src !== image.previewUrl) {
      elPreviewImg.src = image.previewUrl;
    }
    applyZoom();
    renderMeta(image);
  }

  const isRunning = status.kind === "running";
  elBtnCancel.hidden = !isRunning;
  elBtnRerun.disabled = isRunning;
  elBtnSheetApply.disabled = isRunning;
  elBtnCopy.disabled = currentPage === null;
  elBtnDownload.disabled = currentPage === null;

  renderProgress();

  if (status.kind === "error") {
    elErrorBar.hidden = false;
    elErrorBar.textContent = status.message;
  } else {
    elErrorBar.hidden = true;
    elErrorBar.textContent = "";
  }

  if (status.kind === "done" && currentPage !== null) {
    renderOutputPane(elPlainOutput, elMarkdownOutput, currentPage, highlightCallbacks);
    renderOverlay();
  } else if (currentPage === null) {
    syncLayerButtons();
    elOverlaySvg.replaceChildren();
    elPlainOutput.replaceChildren();
    elMarkdownOutput.replaceChildren();
    if (!isRunning) {
      const wait = document.createElement("p");
      wait.className = "empty-result";
      wait.textContent = "결과가 없습니다.";
      elPlainOutput.appendChild(wait);
    }
  }

  setOutputMode(outputMode);
  setMobileTab(mobileTab);
}

function runOcr(image: LoadedImage): void {
  const jobId = nextJobId;
  nextJobId += 1;
  activeJobId = jobId;
  hoveredKey = null;
  lockedKey = null;
  currentPage = null;
  const options = readOptions();
  lastRunOptions = options;
  if (engineState === "error") {
    engineState = "idle";
  }

  const startedAt = performance.now();
  status = {
    kind: "running",
    image,
    stage: engineState === "ready" ? "recognizing" : "loading_engine",
    startedAt,
    loadedBytes: 0,
    totalBytes: 0,
  };
  stopTimer();
  timerHandle = window.setInterval(renderProgress, 120);
  renderAll();

  const worker = ensureWorker();
  const copy = image.gray.slice();
  const message: WorkerRequest = {
    kind: "run",
    jobId,
    width: image.width,
    height: image.height,
    pixels: copy.buffer,
    options,
  };
  worker.postMessage(message, [copy.buffer]);
}

async function handleBlob(blob: Blob, name: string, suggestedDpi: number | null): Promise<void> {
  if (activeJobId !== null) {
    activeJobId = null;
    stopTimer();
    terminateWorker();
  }
  status = { kind: "decoding", name };
  elEmptyError.hidden = true;

  try {
    const image = await decodeImageBlob(blob, name);
    revokePreviousImage(image);
    zoomScale = null;
    if (suggestedDpi !== null) {
      elOptDpi.value = String(suggestedDpi);
      syncOptionsUi();
    }
    runOcr(image);
  } catch (err: unknown) {
    const message = err instanceof Error ? err.message : String(err);
    status = { kind: "error", image: null, message };
    renderAll();
  }
}

function cancelActiveJob(): void {
  if (activeJobId === null) {
    return;
  }
  activeJobId = null;
  stopTimer();
  terminateWorker();
  if (currentImage !== null) {
    status = { kind: "error", image: currentImage, message: "취소됨." };
  } else {
    status = { kind: "idle" };
  }
  renderAll();
}

function buildSampleStrip(): void {
  elSampleList.replaceChildren();
  for (const sample of SAMPLES) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "sample-card";
    btn.dataset["sampleId"] = sample.id;

    const thumbWrap = document.createElement("span");
    thumbWrap.className = "sample-thumb-wrap";
    const thumb = document.createElement("img");
    thumb.className = "sample-thumb";
    thumb.src = sample.url;
    thumb.alt = sample.label;
    thumbWrap.appendChild(thumb);
    btn.appendChild(thumbWrap);

    const caption = document.createElement("span");
    caption.className = "sample-caption";
    const name = document.createElement("span");
    name.className = "sample-name";
    name.textContent = sample.label;
    const sep = document.createElement("span");
    sep.className = "sample-sep";
    sep.textContent = DOT_SEP;
    const meta = document.createElement("span");
    meta.className = "sample-meta";
    meta.textContent = sample.meta;
    caption.appendChild(name);
    caption.appendChild(sep);
    caption.appendChild(meta);
    btn.appendChild(caption);

    btn.addEventListener("click", async () => {
      try {
        const res = await fetch(sample.url);
        if (!res.ok) {
          throw new Error(`샘플을 불러오지 못했습니다 (HTTP ${res.status}).`);
        }
        const blob = await res.blob();
        await handleBlob(blob, sample.fileName, sample.dpi);
      } catch (err: unknown) {
        const message = err instanceof Error ? err.message : String(err);
        status = { kind: "error", image: null, message };
        renderAll();
      }
    });

    elSampleList.appendChild(btn);
  }
}

function currentExportText(): string {
  if (currentPage === null) {
    return "";
  }
  return outputMode === "plain" ? currentPage.plainText : currentPage.markdown;
}

elDropzone.addEventListener("click", () => elFileInput.click());
elDropzone.addEventListener("keydown", (event) => {
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    elFileInput.click();
  }
});

elFileInput.addEventListener("change", () => {
  const file = elFileInput.files?.[0];
  elFileInput.value = "";
  if (file !== undefined) {
    void handleBlob(file, file.name, null);
  }
});

elDropzone.addEventListener("dragover", (event) => {
  event.preventDefault();
  elDropzone.classList.add("dragover");
});

elDropzone.addEventListener("dragleave", () => {
  elDropzone.classList.remove("dragover");
});

elDropzone.addEventListener("drop", (event) => {
  event.preventDefault();
  elDropzone.classList.remove("dragover");
  const file = event.dataTransfer?.files?.[0];
  if (file !== undefined) {
    void handleBlob(file, file.name, null);
  }
});

window.addEventListener("dragover", (event) => event.preventDefault());
window.addEventListener("drop", (event) => {
  event.preventDefault();
  const file = event.dataTransfer?.files?.[0];
  if (file !== undefined && !elWorkspaceView.hidden) {
    void handleBlob(file, file.name, null);
  }
});

window.addEventListener("paste", (event) => {
  const items = event.clipboardData?.items;
  if (items === undefined) {
    return;
  }
  for (const item of Array.from(items)) {
    if (item.type.startsWith("image/")) {
      const file = item.getAsFile();
      if (file !== null) {
        event.preventDefault();
        const ext = file.type.split("/")[1] || "png";
        void handleBlob(file, file.name || `clipboard.${ext}`, null);
      }
      return;
    }
  }
});

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !elOptionsSheet.hidden) {
    closeOptionsSheet();
  }
});

elBtnNewImage.addEventListener("click", () => {
  if (activeJobId !== null) {
    activeJobId = null;
    stopTimer();
    terminateWorker();
  }
  revokePreviousImage(null);
  currentPage = null;
  lastRunOptions = null;
  hoveredKey = null;
  lockedKey = null;
  status = { kind: "idle" };
  renderAll();
});

elOptDpi.addEventListener("change", syncOptionsUi);
elOptLm.addEventListener("change", syncOptionsUi);
elOptConf.addEventListener("input", syncOptionsUi);

elSheetDpi.addEventListener("change", () => {
  elOptDpi.value = elSheetDpi.value;
  syncOptionsUi();
});
elSheetLm.addEventListener("change", () => {
  elOptLm.checked = elSheetLm.checked;
  syncOptionsUi();
});
elSheetConf.addEventListener("input", () => {
  elOptConf.value = elSheetConf.value;
  syncOptionsUi();
});

elBtnRerun.addEventListener("click", () => {
  if (currentImage !== null) {
    runOcr(currentImage);
  }
});

elBtnSheetApply.addEventListener("click", () => {
  closeOptionsSheet();
  if (currentImage !== null) {
    runOcr(currentImage);
  }
});

elBtnOpenSheet.addEventListener("click", openOptionsSheet);
elBtnCloseSheet.addEventListener("click", closeOptionsSheet);
elSheetBackdrop.addEventListener("click", closeOptionsSheet);

elBtnCancel.addEventListener("click", cancelActiveJob);

function bindLayerToggle(btn: HTMLButtonElement, key: keyof OverlayLayers): void {
  btn.addEventListener("click", () => {
    layers = { ...layers, [key]: !layers[key] };
    renderOverlay();
  });
}

bindLayerToggle(elLayerWords, "words");
bindLayerToggle(elLayerLines, "lines");
bindLayerToggle(elLayerTables, "tables");
bindLayerToggle(elLayerRules, "rules");

elZoomOut.addEventListener("click", () => {
  if (currentImage === null) {
    return;
  }
  const base = zoomScale ?? 0.5;
  zoomScale = Math.max(0.2, Math.round((base - 0.2) * 10) / 10);
  applyZoom();
});

elZoomIn.addEventListener("click", () => {
  if (currentImage === null) {
    return;
  }
  const base = zoomScale ?? 0.5;
  zoomScale = Math.min(3, Math.round((base + 0.2) * 10) / 10);
  applyZoom();
});

elZoomFit.addEventListener("click", () => {
  zoomScale = null;
  applyZoom();
});

elOverlaySvg.addEventListener("click", () => {
  lockedKey = null;
  applyHighlight();
});

elTabPlain.addEventListener("click", () => setOutputMode("plain"));
elTabMarkdown.addEventListener("click", () => setOutputMode("markdown"));

document.querySelectorAll<HTMLButtonElement>("[data-mobile-tab]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const tab = btn.dataset["mobileTab"];
    if (tab === "original" || tab === "overlay" || tab === "text") {
      setMobileTab(tab);
    }
  });
});

elBtnCopy.addEventListener("click", async () => {
  const text = currentExportText();
  if (text.length === 0) {
    return;
  }
  try {
    await navigator.clipboard.writeText(text);
    elBtnCopyLabel.textContent = "복사됨";
    elCopyIcon.style.display = "none";
    elCopyCheckIcon.style.display = "block";
    showToast("복사됨");
    window.setTimeout(() => {
      elBtnCopyLabel.textContent = "복사";
      elCopyIcon.style.display = "block";
      elCopyCheckIcon.style.display = "none";
    }, 1500);
  } catch {
    showToast("복사 실패");
  }
});

elBtnDownload.addEventListener("click", () => {
  const text = currentExportText();
  if (text.length === 0) {
    return;
  }
  const ext = outputMode === "plain" ? "txt" : "md";
  const baseName = (currentImage?.name ?? "ocrleaf-result").replace(/\.[^.]+$/, "");
  const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = `${baseName}.${ext}`;
  document.body.appendChild(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(url);
});

buildSampleStrip();
syncOptionsUi();
renderAll();
