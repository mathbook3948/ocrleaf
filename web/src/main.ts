import "./style.css";
import { decodeImageBlob } from "./image";
import { SAMPLE_PREVIEWS } from "./preview-data";
import type { SamplePreview } from "./preview-data";
import { buildOverlaySvg, renderOutputPane } from "./render";
import { getLocale, initI18n, onLocaleChange, setLocale, t } from "./i18n";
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
const elMobileFileName = getElement("mobile-file-name", HTMLSpanElement);
const elBtnBackMobile = getElement("btn-back-mobile", HTMLButtonElement);
const elBtnCancelMobile = getElement("btn-cancel-mobile", HTMLButtonElement);
const elBtnOpenSheet = getElement("btn-open-sheet", HTMLButtonElement);

const elEmptyView = getElement("empty-view", HTMLElement);
const elWorkspaceView = getElement("workspace-view", HTMLElement);
const elFileInput = getElement("file-input", HTMLInputElement);
const elBtnChooseFile = getElement("btn-choose-file", HTMLButtonElement);
const elSampleList = getElement("sample-list", HTMLDivElement);
const elEmptyError = getElement("empty-error", HTMLParagraphElement);
const elDragOverlay = getElement("drag-overlay", HTMLDivElement);
const elPreviewFileMeta = getElement("preview-file-meta", HTMLSpanElement);
const elPreviewBadge = getElement("preview-badge", HTMLSpanElement);
const elPreviewSampleImg = getElement("preview-sample-img", HTMLImageElement);
const elPreviewSampleSvg = getSvgElement("preview-sample-svg");
const elPreviewMdList = getElement("preview-md-list", HTMLDivElement);
const elPreviewTabs = getElement("preview-tabs", HTMLDivElement);
const elBtnRunPreview = getElement("btn-run-preview", HTMLButtonElement);

const elBtnBack = getElement("btn-back", HTMLButtonElement);
const elFileName = getElement("file-name", HTMLSpanElement);
const elMetaSummary = getElement("meta-summary", HTMLSpanElement);
const elBtnSettings = getElement("btn-settings", HTMLButtonElement);
const elSettingsPopover = getElement("settings-popover", HTMLDivElement);
const elOptConf = getElement("opt-conf", HTMLInputElement);
const elOptConfVal = getElement("opt-conf-val", HTMLSpanElement);
const elOptLm = getElement("opt-lm", HTMLInputElement);
const elBtnCancel = getElement("btn-cancel", HTMLButtonElement);
const elBtnRerun = getElement("btn-rerun", HTMLButtonElement);
const elBtnCopyPrimary = getElement("btn-copy-primary", HTMLButtonElement);

const elNoticeBar = getElement("notice-bar", HTMLDivElement);
const elErrorBar = getElement("error-bar", HTMLDivElement);
const elErrorText = getElement("error-text", HTMLSpanElement);
const elBtnRetry = getElement("btn-retry", HTMLButtonElement);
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
const elToggleOverlay = getElement("toggle-overlay", HTMLInputElement);
const elImageStage = getElement("image-stage", HTMLDivElement);
const elPreviewImg = getElement("preview-img", HTMLImageElement);
const elOverlaySvg = getSvgElement("overlay-svg");

const elTabPlain = getElement("tab-plain", HTMLButtonElement);
const elTabMarkdown = getElement("tab-markdown", HTMLButtonElement);
const elWordCount = getElement("word-count", HTMLSpanElement);
const elBtnDownload = getElement("btn-download", HTMLButtonElement);
const elBtnCopyIcon = getElement("btn-copy-icon", HTMLButtonElement);
const elCopyIcon = getSvgElement("copy-icon");
const elCopyCheckIcon = getSvgElement("copy-check-icon");
const elPlainOutput = getElement("plain-output", HTMLDivElement);
const elMarkdownOutput = getElement("markdown-output", HTMLDivElement);

const elSheetBackdrop = getElement("sheet-backdrop", HTMLDivElement);
const elOptionsSheet = getElement("options-sheet", HTMLDivElement);
const elBtnCloseSheet = getElement("btn-close-sheet", HTMLButtonElement);
const elSheetLm = getElement("sheet-lm", HTMLInputElement);
const elSheetConf = getElement("sheet-conf", HTMLInputElement);
const elSheetConfVal = getElement("sheet-conf-val", HTMLSpanElement);
const elBtnSheetApply = getElement("btn-sheet-apply", HTMLButtonElement);
const elToast = getElement("toast", HTMLDivElement);

let status: AppStatus = { kind: "idle" };
let engineState: EngineState = "idle";
let selectedDpi = 300;
let uploadDpi = 300;
let latestIntake = 0;
let languageModel = true;
let outputMode: OutputMode = "plain";
let mobileTab: MobileTab = "overlay";
let zoomScale: number | null = null;
let showOverlay = true;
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
let dragDepth = 0;
let activePreviewId = "table";

const SVG_NS = "http://www.w3.org/2000/svg";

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
  const conf = Number(elOptConf.value);
  return {
    dpi: selectedDpi,
    languageModel,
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
  elSheetConf.value = elOptConf.value;
  elSheetConfVal.textContent = confText;
  elOptLm.checked = languageModel;
  elSheetLm.checked = languageModel;
  document.querySelectorAll<HTMLButtonElement>("[data-dpi]").forEach((btn) => {
    const active = Number(btn.dataset["dpi"]) === selectedDpi;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-pressed", String(active));
  });
  updateRangeFill(elOptConf);
  updateRangeFill(elSheetConf);
  updateRerunEmphasis();
}

function updateRerunEmphasis(): void {
  const isDirty = lastRunOptions !== null && !optionsEqual(readOptions(), lastRunOptions);
  elBtnRerun.classList.toggle("ctrl-dirty", isDirty);
}

function stopTimer(): void {
  if (timerHandle !== null) {
    window.clearInterval(timerHandle);
    timerHandle = null;
  }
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
    const ratio = status.totalBytes > 0 ? Math.min(1, status.loadedBytes / status.totalBytes) : 0.15;
    elProgressText.textContent = t("progressLoading");
    elProgressFill.style.width = `${Math.max(8, Math.round(ratio * 100))}%`;
    return;
  }

  elProgressText.textContent = t("progressAnalyzing", { s: (elapsedMs / 1000).toFixed(1) });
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
      return;
    }
    if (activeJobId === null || data.jobId !== activeJobId) {
      return;
    }
    if (data.kind === "stage") {
      if (data.stage === "loading_engine" && engineState !== "ready") {
        engineState = "loading";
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
    const message = event.message || t("workerError");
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
}

function revokePreviousImage(next: LoadedImage | null): void {
  if (currentImage !== null && currentImage !== next) {
    URL.revokeObjectURL(currentImage.previewUrl);
  }
  currentImage = next;
}

function zoomBy(step: number): void {
  if (currentImage === null) {
    return;
  }
  const shown = zoomScale ?? elImageStage.clientWidth / currentImage.width;
  zoomScale = Math.min(3, Math.max(0.05, shown * step));
  applyZoom();
}

function applyZoom(): void {
  if (currentImage === null || zoomScale === null) {
    elImageStage.style.width = "100%";
    elImageStage.style.maxWidth = "100%";
    elZoomFit.textContent = t("zoomFit");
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
  elToggleOverlay.checked = showOverlay;
}

function renderOverlay(): void {
  syncLayerButtons();
  if (currentImage === null || currentPage === null) {
    elOverlaySvg.replaceChildren();
    return;
  }
  const hidden = !showOverlay || mobileTab === "original";
  elOverlaySvg.style.display = hidden ? "none" : "block";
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
  const hidden = !showOverlay || tab === "original";
  elOverlaySvg.style.display = hidden ? "none" : "block";
}

function renderMeta(image: LoadedImage): void {
  elFileName.textContent = image.name;
  elMobileFileName.textContent = image.name;
  const parts: string[] = [`${image.width}${TIMES}${image.height}`];
  if (status.kind === "done") {
    const wordCount = status.page.lines.reduce((sum, line) => sum + line.words.length, 0);
    elWordCount.textContent = t("wordCount", { n: wordCount });
    parts.push(t("lineCount", { n: status.page.lines.length }));
    if (status.page.tables.length > 0) {
      parts.push(t("tableCount", { n: status.page.tables.length }));
    }
    if (status.page.rotation !== 0) {
      parts.push(t("rotation", { n: status.page.rotation }));
    }
    if (Math.abs(status.page.skew) >= 0.1) {
      parts.push(t("skew", { n: status.page.skew.toFixed(1) }));
    }
    parts.push(`${(status.elapsedMs / 1000).toFixed(1)}s`);
  } else {
    elWordCount.textContent = "";
  }
  elMetaSummary.textContent = parts.join(DOT_SEP);

  if (image.downscaled) {
    elNoticeBar.hidden = false;
    elNoticeBar.textContent = t("noticeDownscaled", {
      ow: image.originalWidth,
      oh: image.originalHeight,
      w: image.width,
      h: image.height,
      times: TIMES,
    });
  } else {
    elNoticeBar.hidden = true;
    elNoticeBar.textContent = "";
  }
}

function closePopover(): void {
  elSettingsPopover.hidden = true;
  elBtnSettings.setAttribute("aria-expanded", "false");
}

function togglePopover(): void {
  const nextHidden = !elSettingsPopover.hidden;
  elSettingsPopover.hidden = nextHidden;
  elBtnSettings.setAttribute("aria-expanded", String(!nextHidden));
}

function openOptionsSheet(): void {
  elSheetBackdrop.hidden = false;
  elOptionsSheet.hidden = false;
  elSheetBackdrop.classList.add("open");
  elOptionsSheet.classList.add("open");
}

function closeOptionsSheet(): void {
  elSheetBackdrop.classList.remove("open");
  elOptionsSheet.classList.remove("open");
  elSheetBackdrop.hidden = true;
  elOptionsSheet.hidden = true;
}

function returnToEmpty(): void {
  startIntake();
  if (activeJobId !== null) {
    activeJobId = null;
    stopTimer();
    terminateWorker();
  }
  closePopover();
  closeOptionsSheet();
  revokePreviousImage(null);
  currentPage = null;
  lastRunOptions = null;
  hoveredKey = null;
  lockedKey = null;
  status = { kind: "idle" };
  renderAll();
}

function renderAll(): void {
  const showWorkspace =
    status.kind === "running" || status.kind === "done" || (status.kind === "error" && status.image !== null);
  elApp.dataset["view"] = showWorkspace ? "workspace" : "empty";
  elEmptyView.hidden = showWorkspace;
  elWorkspaceView.hidden = !showWorkspace;

  updateRerunEmphasis();

  if (!showWorkspace) {
    closePopover();
    closeOptionsSheet();
    elBtnCancel.hidden = true;
    elBtnCancelMobile.hidden = true;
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
  elBtnCancelMobile.hidden = !isRunning;
  elBtnOpenSheet.hidden = isRunning;
  elBtnRerun.disabled = isRunning;
  elBtnSheetApply.disabled = isRunning;
  elBtnCopyPrimary.disabled = currentPage === null;
  elBtnCopyIcon.disabled = currentPage === null;
  elBtnDownload.disabled = currentPage === null;

  renderProgress();

  if (status.kind === "error") {
    elErrorBar.hidden = false;
    elErrorText.textContent = status.message;
  } else {
    elErrorBar.hidden = true;
    elErrorText.textContent = "";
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
      wait.textContent = t("noResult");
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
    locale: getLocale(),
  };
  worker.postMessage(message, [copy.buffer]);
}

async function handleBlob(
  blob: Blob,
  name: string,
  suggestedDpi: number | null,
  intake: number = startIntake(),
): Promise<void> {
  if (activeJobId !== null) {
    activeJobId = null;
    stopTimer();
    terminateWorker();
  }
  status = { kind: "decoding", name };
  elEmptyError.hidden = true;

  try {
    const image = await decodeImageBlob(blob, name);
    if (intake !== latestIntake) {
      URL.revokeObjectURL(image.previewUrl);
      return;
    }
    revokePreviousImage(image);
    zoomScale = null;
    selectedDpi = suggestedDpi ?? uploadDpi;
    syncOptionsUi();
    runOcr(image);
  } catch (err: unknown) {
    if (intake !== latestIntake) {
      return;
    }
    const message = err instanceof Error ? err.message : String(err);
    status = { kind: "error", image: currentImage, message };
    renderAll();
  }
}

function startIntake(): number {
  latestIntake += 1;
  return latestIntake;
}

function cancelActiveJob(): void {
  if (activeJobId === null) {
    return;
  }
  activeJobId = null;
  stopTimer();
  terminateWorker();
  if (currentImage !== null) {
    status = { kind: "error", image: currentImage, message: t("canceled") };
  } else {
    status = { kind: "idle" };
  }
  renderAll();
}

async function triggerSampleById(sampleId: string): Promise<void> {
  const sample = SAMPLES.find((item) => item.id === sampleId);
  if (sample === undefined) {
    return;
  }
  const intake = startIntake();
  try {
    const res = await fetch(sample.url);
    if (!res.ok) {
      throw new Error(t("sampleLoadError", { status: res.status }));
    }
    const blob = await res.blob();
    if (intake !== latestIntake) {
      return;
    }
    await handleBlob(blob, sample.fileName, sample.dpi, intake);
  } catch (err: unknown) {
    if (intake !== latestIntake) {
      return;
    }
    const message = err instanceof Error ? err.message : String(err);
    status = { kind: "error", image: null, message };
    renderAll();
  }
}

function renderHeroPreview(preview: SamplePreview): void {
  activePreviewId = preview.id;
  elPreviewFileMeta.textContent = `${preview.fileName}${DOT_SEP}${preview.width}${TIMES}${preview.height}${DOT_SEP}${preview.dpi} DPI`;
  elPreviewBadge.textContent = t(preview.badgeKey);
  elPreviewSampleImg.src = preview.url;
  elPreviewSampleImg.alt = t("previewAlt", { name: preview.fileName });

  elPreviewSampleSvg.setAttribute("viewBox", `0 0 ${preview.width} ${preview.height}`);
  elPreviewSampleSvg.replaceChildren();
  const unit = Math.max(1.5, Math.max(preview.width, preview.height) / 560);

  for (const box of preview.tableBoxes) {
    const rect = document.createElementNS(SVG_NS, "rect");
    rect.setAttribute("x", String(box.x));
    rect.setAttribute("y", String(box.y));
    rect.setAttribute("width", String(Math.max(1, box.w)));
    rect.setAttribute("height", String(Math.max(1, box.h)));
    rect.setAttribute("fill", "rgba(14, 126, 78, 0.04)");
    rect.setAttribute("stroke", "#0e7e4e");
    rect.setAttribute("stroke-width", String(unit * 1.6));
    elPreviewSampleSvg.appendChild(rect);
  }

  for (const box of preview.wordBoxes) {
    const rect = document.createElementNS(SVG_NS, "rect");
    rect.setAttribute("x", String(box.x));
    rect.setAttribute("y", String(box.y));
    rect.setAttribute("width", String(Math.max(1, box.w)));
    rect.setAttribute("height", String(Math.max(1, box.h)));
    rect.setAttribute("fill", "rgba(14, 126, 78, 0.08)");
    rect.setAttribute("stroke", "rgba(14, 126, 78, 0.45)");
    rect.setAttribute("stroke-width", String(unit * 0.7));
    elPreviewSampleSvg.appendChild(rect);
  }

  elPreviewMdList.replaceChildren();
  const lines = preview.markdownLines.slice(0, 13);
  lines.forEach((line, index) => {
    const row = document.createElement("div");
    row.className = "preview-md-row";
    const num = document.createElement("span");
    num.className = "preview-md-no";
    num.textContent = String(index + 1);
    const code = document.createElement("span");
    code.className = "preview-md-text";
    code.textContent = line.length > 0 ? line : " ";
    row.appendChild(num);
    row.appendChild(code);
    elPreviewMdList.appendChild(row);
  });

  elPreviewTabs.querySelectorAll<HTMLButtonElement>("[data-preview-id]").forEach((btn) => {
    const active = btn.dataset["previewId"] === preview.id;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
}

function buildPreviewTabs(): void {
  elPreviewTabs.replaceChildren();
  for (const preview of SAMPLE_PREVIEWS) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.role = "tab";
    btn.className = "preview-tab";
    btn.dataset["previewId"] = preview.id;
    btn.textContent = t(preview.tabKey);
    btn.setAttribute("aria-selected", String(preview.id === activePreviewId));
    btn.addEventListener("click", () => renderHeroPreview(preview));
    elPreviewTabs.appendChild(btn);
  }
  const initial = SAMPLE_PREVIEWS.find((item) => item.id === activePreviewId) ?? SAMPLE_PREVIEWS[0];
  if (initial !== undefined) {
    renderHeroPreview(initial);
  }
}

function buildSampleGrid(): void {
  elSampleList.replaceChildren();
  for (const sample of SAMPLES) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "sample-btn";
    btn.dataset["sampleId"] = sample.id;

    const frame = document.createElement("span");
    frame.className = "sample-frame";
    const img = document.createElement("img");
    img.className = "sample-img";
    img.src = sample.url;
    img.alt = t(sample.labelKey);
    frame.appendChild(img);
    btn.appendChild(frame);

    const metaWrap = document.createElement("span");
    metaWrap.className = "sample-caption";
    const title = document.createElement("span");
    title.className = "sample-title";
    title.textContent = t(sample.labelKey);
    const meta = document.createElement("span");
    meta.className = "sample-meta";
    meta.textContent = t(sample.metaKey);
    metaWrap.appendChild(title);
    metaWrap.appendChild(meta);
    btn.appendChild(metaWrap);

    btn.addEventListener("click", () => void triggerSampleById(sample.id));

    elSampleList.appendChild(btn);
  }
}

function currentExportText(): string {
  if (currentPage === null) {
    return "";
  }
  return outputMode === "plain" ? currentPage.plainText : currentPage.markdown;
}

async function copyCurrentText(): Promise<void> {
  const text = currentExportText();
  if (text.length === 0) {
    return;
  }
  try {
    await navigator.clipboard.writeText(text);
    elBtnCopyPrimary.textContent = t("copied");
    elCopyIcon.style.display = "none";
    elCopyCheckIcon.style.display = "block";
    showToast(t("copied"));
    window.setTimeout(() => {
      elBtnCopyPrimary.textContent = t("btnCopyPrimary");
      elCopyIcon.style.display = "block";
      elCopyCheckIcon.style.display = "none";
    }, 1500);
  } catch {
    showToast(t("copyFailed"));
  }
}

elBtnChooseFile.addEventListener("click", () => elFileInput.click());

elFileInput.addEventListener("change", () => {
  const file = elFileInput.files?.[0];
  elFileInput.value = "";
  if (file !== undefined) {
    void handleBlob(file, file.name, null);
  }
});

window.addEventListener("dragenter", (event) => {
  if (!event.dataTransfer?.types.includes("Files")) {
    return;
  }
  event.preventDefault();
  dragDepth += 1;
  elDragOverlay.hidden = false;
});

window.addEventListener("dragover", (event) => {
  if (event.dataTransfer?.types.includes("Files")) {
    event.preventDefault();
  }
});

window.addEventListener("dragleave", () => {
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth === 0) {
    elDragOverlay.hidden = true;
  }
});

window.addEventListener("drop", (event) => {
  event.preventDefault();
  dragDepth = 0;
  elDragOverlay.hidden = true;
  const file = event.dataTransfer?.files?.[0];
  if (file !== undefined) {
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

document.addEventListener("click", (event) => {
  if (elSettingsPopover.hidden) {
    return;
  }
  const target = event.target;
  if (target instanceof Node && !elSettingsPopover.contains(target) && !elBtnSettings.contains(target)) {
    closePopover();
  }
});

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    closePopover();
    closeOptionsSheet();
  }
});

elBtnBack.addEventListener("click", returnToEmpty);
elBtnBackMobile.addEventListener("click", returnToEmpty);

elOptLm.addEventListener("change", () => {
  languageModel = elOptLm.checked;
  syncOptionsUi();
});

elSheetLm.addEventListener("change", () => {
  languageModel = elSheetLm.checked;
  syncOptionsUi();
});

document.querySelectorAll<HTMLButtonElement>("[data-dpi]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const val = Number(btn.dataset["dpi"]);
    if (Number.isFinite(val)) {
      selectedDpi = val;
      uploadDpi = val;
      syncOptionsUi();
    }
  });
});

elOptConf.addEventListener("input", syncOptionsUi);
elSheetConf.addEventListener("input", () => {
  elOptConf.value = elSheetConf.value;
  syncOptionsUi();
});

elBtnSettings.addEventListener("click", togglePopover);
elBtnOpenSheet.addEventListener("click", openOptionsSheet);
elBtnCloseSheet.addEventListener("click", closeOptionsSheet);
elSheetBackdrop.addEventListener("click", closeOptionsSheet);

elBtnRerun.addEventListener("click", () => {
  closePopover();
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

elBtnCancel.addEventListener("click", cancelActiveJob);
elBtnCancelMobile.addEventListener("click", cancelActiveJob);
elBtnRetry.addEventListener("click", () => {
  if (currentImage !== null) {
    runOcr(currentImage);
  }
});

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

elToggleOverlay.addEventListener("change", () => {
  showOverlay = elToggleOverlay.checked;
  renderOverlay();
});

elZoomOut.addEventListener("click", () => zoomBy(1 / 1.25));
elZoomIn.addEventListener("click", () => zoomBy(1.25));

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

elBtnCopyPrimary.addEventListener("click", () => void copyCurrentText());
elBtnCopyIcon.addEventListener("click", () => void copyCurrentText());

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

elBtnRunPreview.addEventListener("click", () => void triggerSampleById(activePreviewId));

function bindLocaleSwitches(): void {
  const buttons = document.querySelectorAll<HTMLButtonElement>("[data-locale]");
  const syncPressed = (): void => {
    const active = getLocale();
    buttons.forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.dataset["locale"] === active));
    });
  };
  buttons.forEach((btn) => {
    btn.addEventListener("click", () => {
      const next = btn.dataset["locale"];
      if (next === "ko" || next === "en") {
        setLocale(next);
      }
    });
  });
  syncPressed();
  onLocaleChange(syncPressed);
}

initI18n();
bindLocaleSwitches();
buildSampleGrid();
buildPreviewTabs();
syncOptionsUi();
renderAll();
onLocaleChange(() => {
  buildSampleGrid();
  buildPreviewTabs();
  syncOptionsUi();
  renderAll();
});
