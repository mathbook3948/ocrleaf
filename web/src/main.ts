import "./style.css";
import { decodeImageBlob } from "./image";
import { SAMPLE_PREVIEWS } from "./preview-data";
import type { SamplePreview } from "./preview-data";
import { buildOverlaySvg, renderOutputPane } from "./render";
import { getLocale, initI18n, onLocaleChange, setLocale, t, tCount } from "./i18n";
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
const AUTO_DPI = "auto";
const MIN_ZOOM = 0.05;
const MAX_ZOOM = 4;
const ZOOM_STEP = 1.25;

function getElement<T extends HTMLElement>(id: string, ctor: new () => T): T {
  const el = document.getElementById(id);
  if (el === null || !(el instanceof ctor)) {
    throw new Error(`Missing required element: ${id}`);
  }
  return el;
}

function getSvgElement(id: string): SVGSVGElement {
  const el = document.getElementById(id);
  if (!(el instanceof SVGSVGElement)) {
    throw new Error(`Missing required SVG element: ${id}`);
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
const elBtnDismissError = getElement("btn-dismiss-error", HTMLButtonElement);
const elProgressBar = getElement("progress-bar", HTMLDivElement);
const elProgressSpinner = getElement("progress-spinner", HTMLSpanElement);
const elProgressText = getElement("progress-text", HTMLSpanElement);
const elProgressTrack = getElement("progress-track", HTMLDivElement);
const elProgressFill = getElement("progress-fill", HTMLDivElement);

const elSplitPanes = getElement("split-panes", HTMLDivElement);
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
const elBtnSheetCancel = getElement("btn-sheet-cancel", HTMLButtonElement);
const elBtnSheetApply = getElement("btn-sheet-apply", HTMLButtonElement);
const elToast = getElement("toast", HTMLDivElement);

const FOCUSABLE_SELECTOR =
  'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';

let status: AppStatus = { kind: "idle" };
let engineState: EngineState = "idle";
let selectedDpi: number | null = null;
let workspaceLoadError: string | null = null;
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
let loadSeq = 0;
let currentImage: LoadedImage | null = null;
let currentPage: OcrPage | null = null;
let lastRunOptions: OcrOptions | null = null;
let timerHandle: number | null = null;
let toastTimer: number | null = null;
let copyTimer: number | null = null;
let dragDepth = 0;
let activePreviewId = "table";
let sheetReturnFocus: HTMLElement | null = null;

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
    const active = btn.dataset["dpi"] === (selectedDpi === null ? AUTO_DPI : String(selectedDpi));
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
    engineState = "idle";
  }
}

function revokePreviousImage(next: LoadedImage | null): void {
  if (currentImage !== null && currentImage !== next) {
    URL.revokeObjectURL(currentImage.previewUrl);
  }
  currentImage = next;
}

function effectiveZoomScale(image: LoadedImage): number {
  if (zoomScale !== null) {
    return zoomScale;
  }
  const renderedWidth = elImageStage.getBoundingClientRect().width;
  if (renderedWidth > 0 && image.width > 0) {
    return renderedWidth / image.width;
  }
  return 1;
}

function stepZoom(direction: -1 | 1): void {
  if (currentImage === null) {
    return;
  }
  const base = effectiveZoomScale(currentImage);
  const next = direction > 0 ? base * ZOOM_STEP : base / ZOOM_STEP;
  const minScale = Math.min(MIN_ZOOM, base);
  const maxScale = Math.max(MAX_ZOOM, base);
  zoomScale = Math.min(maxScale, Math.max(minScale, next));
  applyZoom();
}

function applyZoom(): void {
  if (currentImage === null || zoomScale === null) {
    elImageStage.style.width = "100%";
    elImageStage.style.maxWidth = "100%";
    elZoomFit.textContent = t("zoomFit");
    return;
  }
  const px = Math.max(1, Math.round(currentImage.width * zoomScale));
  elImageStage.style.width = `${px}px`;
  elImageStage.style.maxWidth = "none";
  elZoomFit.textContent = `${Math.max(1, Math.round(zoomScale * 100))}%`;
}

function isOverlayLayerKey(value: string | undefined): value is keyof OverlayLayers {
  return value === "words" || value === "lines" || value === "tables" || value === "rules";
}

function nextLoadSeq(): number {
  loadSeq += 1;
  return loadSeq;
}

function copyLabelForMode(mode: OutputMode): string {
  return t(mode === "plain" ? "btnCopyPlain" : "btnCopyMarkdown");
}

function resetCopyFeedback(): void {
  if (copyTimer !== null) {
    window.clearTimeout(copyTimer);
    copyTimer = null;
  }
  elCopyIcon.toggleAttribute("hidden", false);
  elCopyCheckIcon.toggleAttribute("hidden", true);
  syncCopyControls();
}

function syncCopyControls(): void {
  const label = copyLabelForMode(outputMode);
  elBtnCopyPrimary.textContent = copyTimer === null ? label : t("copied");
  elBtnCopyIcon.setAttribute("aria-label", label);
  elBtnCopyIcon.setAttribute("title", label);
}

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (el) => !el.hidden && el.offsetParent !== null,
  );
}

function applyHighlight(): void {
  const activeKey = hoveredKey ?? lockedKey;
  const boxes = elOverlaySvg.querySelectorAll<SVGRectElement>("rect[data-key]");
  boxes.forEach((box) => {
    box.classList.toggle("active", activeKey !== null && box.dataset["key"] === activeKey);
  });
  const chips = elPlainOutput.querySelectorAll<HTMLSpanElement>("span[data-key]");
  chips.forEach((chip) => {
    const key = chip.dataset["key"];
    chip.classList.toggle("active", activeKey !== null && key === activeKey);
    chip.setAttribute("aria-pressed", String(lockedKey !== null && key === lockedKey));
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
  document.querySelectorAll<HTMLButtonElement>("[data-layer]").forEach((btn) => {
    const key = btn.dataset["layer"];
    if (isOverlayLayerKey(key)) {
      btn.setAttribute("aria-pressed", String(layers[key]));
    }
  });
  elToggleOverlay.checked = showOverlay;
  elOverlaySvg.toggleAttribute("hidden", !showOverlay);
}

function renderOverlay(): void {
  syncLayerButtons();
  if (currentImage === null || currentPage === null) {
    elOverlaySvg.replaceChildren();
    return;
  }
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
  syncCopyControls();
}

function setMobileTab(tab: MobileTab): void {
  mobileTab = tab;
  elSplitPanes.dataset["mobileTab"] = tab;
  document.querySelectorAll<HTMLButtonElement>("[data-mobile-tab]").forEach((btn) => {
    const active = btn.dataset["mobileTab"] === tab;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
}

function renderMeta(image: LoadedImage): void {
  elFileName.textContent = image.name;
  elMobileFileName.textContent = image.name;
  const parts: string[] = [`${image.width}${TIMES}${image.height}`];
  if (status.kind === "done") {
    const wordCount = status.page.lines.reduce((sum, line) => sum + line.words.length, 0);
    elWordCount.textContent = tCount("wordCountOne", "wordCount", wordCount, { n: wordCount });
    parts.push(tCount("lineCountOne", "lineCount", status.page.lines.length, { n: status.page.lines.length }));
    if (status.page.tables.length > 0) {
      parts.push(tCount("tableCountOne", "tableCount", status.page.tables.length, { n: status.page.tables.length }));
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

function positionSettingsPopover(): void {
  if (elSettingsPopover.hidden) {
    return;
  }
  elSettingsPopover.style.left = "0px";
  elSettingsPopover.style.right = "auto";
  const margin = 12;
  const rect = elSettingsPopover.getBoundingClientRect();
  let shift = 0;
  if (rect.right > window.innerWidth - margin) {
    shift = window.innerWidth - margin - rect.right;
  }
  if (rect.left + shift < margin) {
    shift = margin - rect.left;
  }
  if (shift !== 0) {
    elSettingsPopover.style.left = `${Math.round(shift)}px`;
  }
}

function closePopover(restoreFocus = false): void {
  if (elSettingsPopover.hidden) {
    return;
  }
  elSettingsPopover.hidden = true;
  elSettingsPopover.style.left = "";
  elSettingsPopover.style.right = "";
  elBtnSettings.setAttribute("aria-expanded", "false");
  if (restoreFocus) {
    elBtnSettings.focus();
  }
}

function togglePopover(): void {
  if (!elSettingsPopover.hidden) {
    closePopover(false);
    return;
  }
  elSettingsPopover.hidden = false;
  elBtnSettings.setAttribute("aria-expanded", "true");
  positionSettingsPopover();
}

function openOptionsSheet(): void {
  if (!elOptionsSheet.hidden) {
    return;
  }
  sheetReturnFocus =
    document.activeElement instanceof HTMLElement ? document.activeElement : elBtnOpenSheet;
  elSheetBackdrop.hidden = false;
  elOptionsSheet.hidden = false;
  elSheetBackdrop.classList.add("open");
  elOptionsSheet.classList.add("open");
  const focusables = getFocusableElements(elOptionsSheet);
  (focusables[0] ?? elOptionsSheet).focus();
}

function closeOptionsSheet(restoreFocus = true): void {
  if (elOptionsSheet.hidden) {
    return;
  }
  elSheetBackdrop.classList.remove("open");
  elOptionsSheet.classList.remove("open");
  elSheetBackdrop.hidden = true;
  elOptionsSheet.hidden = true;
  const target = sheetReturnFocus;
  sheetReturnFocus = null;
  if (restoreFocus) {
    if (target !== null && target.isConnected && target.offsetParent !== null) {
      target.focus();
    } else if (elBtnOpenSheet.offsetParent !== null) {
      elBtnOpenSheet.focus();
    }
  }
}

function returnToEmpty(): void {
  nextLoadSeq();
  if (activeJobId !== null) {
    activeJobId = null;
    stopTimer();
    terminateWorker();
  }
  resetCopyFeedback();
  closePopover(false);
  closeOptionsSheet(false);
  revokePreviousImage(null);
  currentPage = null;
  lastRunOptions = null;
  workspaceLoadError = null;
  hoveredKey = null;
  lockedKey = null;
  selectedDpi = null;
  syncOptionsUi();
  status = { kind: "idle" };
  renderAll();
}

function renderErrorBar(): void {
  if (workspaceLoadError !== null) {
    elErrorBar.hidden = false;
    elErrorText.textContent = workspaceLoadError;
    elBtnRetry.hidden = true;
    elBtnDismissError.hidden = false;
    return;
  }
  if (status.kind === "error" && status.image !== null) {
    elErrorBar.hidden = false;
    elErrorText.textContent = status.message;
    elBtnRetry.hidden = false;
    elBtnDismissError.hidden = true;
    return;
  }
  elErrorBar.hidden = true;
  elErrorText.textContent = "";
  elBtnRetry.hidden = true;
  elBtnDismissError.hidden = true;
}

function renderAll(): void {
  const showWorkspace =
    status.kind === "running" || status.kind === "done" || (status.kind === "error" && status.image !== null);
  elApp.dataset["view"] = showWorkspace ? "workspace" : "empty";
  elEmptyView.hidden = showWorkspace;
  elWorkspaceView.hidden = !showWorkspace;

  updateRerunEmphasis();
  syncCopyControls();

  if (!showWorkspace) {
    closePopover(false);
    closeOptionsSheet(false);
    elBtnCancel.hidden = true;
    elBtnCancelMobile.hidden = true;
    elBtnSheetCancel.hidden = true;
    renderErrorBar();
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
  elBtnSheetCancel.hidden = !isRunning;
  elBtnRerun.disabled = isRunning;
  elBtnSheetApply.disabled = isRunning;
  elBtnCopyPrimary.disabled = currentPage === null;
  elBtnCopyIcon.disabled = currentPage === null;
  elBtnDownload.disabled = currentPage === null;

  renderProgress();
  renderErrorBar();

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
  nextLoadSeq();
  resetCopyFeedback();
  const jobId = nextJobId;
  nextJobId += 1;
  activeJobId = jobId;
  workspaceLoadError = null;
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
    locale: getLocale(),
    width: image.width,
    height: image.height,
    pixels: copy.buffer,
    options,
  };
  worker.postMessage(message, [copy.buffer]);
}

async function decodeAndRunBlob(
  blob: Blob,
  name: string,
  suggestedDpi: number | null,
  seq: number,
): Promise<void> {
  if (currentImage === null) {
    status = { kind: "decoding", name };
    elEmptyError.hidden = true;
  }

  try {
    const image = await decodeImageBlob(blob, name);
    if (seq !== loadSeq) {
      URL.revokeObjectURL(image.previewUrl);
      return;
    }
    if (activeJobId !== null) {
      activeJobId = null;
      stopTimer();
      terminateWorker();
    }
    workspaceLoadError = null;
    revokePreviousImage(image);
    zoomScale = null;
    selectedDpi = suggestedDpi;
    syncOptionsUi();
    runOcr(image);
  } catch (err: unknown) {
    if (seq !== loadSeq) {
      return;
    }
    const message = err instanceof Error ? err.message : String(err);
    if (currentImage !== null) {
      workspaceLoadError = message;
      renderErrorBar();
      return;
    }
    status = { kind: "error", image: null, message };
    renderAll();
  }
}

async function handleBlob(blob: Blob, name: string, suggestedDpi: number | null): Promise<void> {
  const seq = nextLoadSeq();
  await decodeAndRunBlob(blob, name, suggestedDpi, seq);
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
  const seq = nextLoadSeq();
  if (currentImage === null) {
    status = { kind: "decoding", name: sample.fileName };
    elEmptyError.hidden = true;
  }
  try {
    const res = await fetch(sample.url);
    if (seq !== loadSeq) {
      return;
    }
    if (!res.ok) {
      throw new Error(t("sampleLoadError", { status: res.status }));
    }
    const blob = await res.blob();
    if (seq !== loadSeq) {
      return;
    }
    await decodeAndRunBlob(blob, sample.fileName, sample.dpi, seq);
  } catch (err: unknown) {
    if (seq !== loadSeq) {
      return;
    }
    const message = err instanceof Error ? err.message : String(err);
    if (currentImage !== null) {
      workspaceLoadError = message;
      renderErrorBar();
      return;
    }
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
    if (copyTimer !== null) {
      window.clearTimeout(copyTimer);
      copyTimer = null;
    }
    elBtnCopyPrimary.textContent = t("copied");
    elCopyIcon.toggleAttribute("hidden", true);
    elCopyCheckIcon.toggleAttribute("hidden", false);
    showToast(t("copied"));
    copyTimer = window.setTimeout(() => {
      copyTimer = null;
      elCopyIcon.toggleAttribute("hidden", false);
      elCopyCheckIcon.toggleAttribute("hidden", true);
      syncCopyControls();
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
    closePopover(false);
  }
});

window.addEventListener("resize", () => {
  if (window.innerWidth < 768) {
    closePopover(false);
  } else {
    closeOptionsSheet(false);
    positionSettingsPopover();
  }
});

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    if (!elOptionsSheet.hidden) {
      event.preventDefault();
      closeOptionsSheet(true);
      return;
    }
    if (!elSettingsPopover.hidden) {
      event.preventDefault();
      closePopover(true);
    }
    return;
  }
  if (event.key === "Tab" && !elOptionsSheet.hidden) {
    const focusables = getFocusableElements(elOptionsSheet);
    if (focusables.length === 0) {
      event.preventDefault();
      elOptionsSheet.focus();
      return;
    }
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    if (first === undefined || last === undefined) {
      return;
    }
    const active = document.activeElement;
    if (event.shiftKey) {
      if (active === first || !(active instanceof Node) || !elOptionsSheet.contains(active)) {
        event.preventDefault();
        last.focus();
      }
    } else if (active === last || !(active instanceof Node) || !elOptionsSheet.contains(active)) {
      event.preventDefault();
      first.focus();
    }
  }
});

elBtnBack.addEventListener("click", returnToEmpty);
elBtnBackMobile.addEventListener("click", returnToEmpty);
elBtnCancelMobile.addEventListener("click", cancelActiveJob);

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
    const picked = btn.dataset["dpi"];
    const val = picked === AUTO_DPI ? null : Number(picked);
    if (val === null || Number.isFinite(val)) {
      selectedDpi = val;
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
elBtnCloseSheet.addEventListener("click", () => closeOptionsSheet(true));
elSheetBackdrop.addEventListener("click", () => closeOptionsSheet(true));

elBtnRerun.addEventListener("click", () => {
  closePopover(false);
  if (currentImage !== null) {
    runOcr(currentImage);
  }
});

elBtnSheetCancel.addEventListener("click", () => {
  closeOptionsSheet(true);
  cancelActiveJob();
});

elBtnSheetApply.addEventListener("click", () => {
  closeOptionsSheet(true);
  if (currentImage !== null) {
    runOcr(currentImage);
  }
});

elBtnCancel.addEventListener("click", cancelActiveJob);
elBtnRetry.addEventListener("click", () => {
  if (currentImage !== null) {
    runOcr(currentImage);
  }
});

elBtnDismissError.addEventListener("click", () => {
  workspaceLoadError = null;
  renderErrorBar();
});

document.querySelectorAll<HTMLButtonElement>("[data-layer]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const key = btn.dataset["layer"];
    if (isOverlayLayerKey(key)) {
      layers = { ...layers, [key]: !layers[key] };
      renderOverlay();
    }
  });
});

elToggleOverlay.addEventListener("change", () => {
  showOverlay = elToggleOverlay.checked;
  renderOverlay();
});

elZoomOut.addEventListener("click", () => stepZoom(-1));

elZoomIn.addEventListener("click", () => stepZoom(1));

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
