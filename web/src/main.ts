import "./style.css";
import { decodeImageBlob } from "./image";
import { buildOverlaySvg, renderOutputPane } from "./render";
import { SAMPLES } from "./samples";
import { isWorkerResponse } from "./types";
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

function getElement<T extends HTMLElement>(id: string, ctor: new () => T): T {
  const el = document.getElementById(id);
  if (el === null || !(el instanceof ctor)) {
    throw new Error(`필수 DOM 요소를 찾을 수 없습니다: ${id}`);
  }
  return el;
}

const elEmptyView = getElement("empty-view", HTMLElement);
const elWorkspaceView = getElement("workspace-view", HTMLElement);
const elEngineStatus = getElement("engine-status", HTMLSpanElement);
const elBtnNewImage = getElement("btn-new-image", HTMLButtonElement);
const elDropzone = getElement("dropzone", HTMLDivElement);
const elFileInput = getElement("file-input", HTMLInputElement);
const elSampleGrid = getElement("sample-grid", HTMLDivElement);
const elEmptyError = getElement("empty-error", HTMLParagraphElement);

const elFileName = getElement("file-name", HTMLElement);
const elMetaSummary = getElement("meta-summary", HTMLSpanElement);
const elOptDpi = getElement("opt-dpi", HTMLSelectElement);
const elOptLm = getElement("opt-lm", HTMLInputElement);
const elOptConf = getElement("opt-conf", HTMLInputElement);
const elOptConfVal = getElement("opt-conf-val", HTMLElement);
const elBtnRerun = getElement("btn-rerun", HTMLButtonElement);
const elBtnCancel = getElement("btn-cancel", HTMLButtonElement);
const elNoticeBar = getElement("notice-bar", HTMLDivElement);
const elProgressBar = getElement("progress-bar", HTMLDivElement);
const elProgressFill = getElement("progress-fill", HTMLDivElement);
const elProgressText = getElement("progress-text", HTMLSpanElement);
const elErrorBar = getElement("error-bar", HTMLDivElement);

const elSplitPanes = getElement("split-panes", HTMLDivElement);
const elLayerWords = getElement("layer-words", HTMLInputElement);
const elLayerLines = getElement("layer-lines", HTMLInputElement);
const elLayerTables = getElement("layer-tables", HTMLInputElement);
const elLayerRules = getElement("layer-rules", HTMLInputElement);
const elZoomOut = getElement("zoom-out", HTMLButtonElement);
const elZoomFit = getElement("zoom-fit", HTMLButtonElement);
const elZoomIn = getElement("zoom-in", HTMLButtonElement);
const elImageStage = getElement("image-stage", HTMLDivElement);
const elPreviewImg = getElement("preview-img", HTMLImageElement);
function getSvgElement(id: string): SVGSVGElement {
  const el = document.getElementById(id);
  if (!(el instanceof SVGSVGElement)) {
    throw new Error(`필수 SVG 요소를 찾을 수 없습니다: ${id}`);
  }
  return el;
}

const elOverlaySvg = getSvgElement("overlay-svg");
const elSelectedInfo = getElement("selected-info", HTMLSpanElement);

const elTabPlain = getElement("tab-plain", HTMLButtonElement);
const elTabMarkdown = getElement("tab-markdown", HTMLButtonElement);
const elBtnCopy = getElement("btn-copy", HTMLButtonElement);
const elBtnDownload = getElement("btn-download", HTMLButtonElement);
const elPlainOutput = getElement("plain-output", HTMLDivElement);
const elMarkdownOutput = getElement("markdown-output", HTMLDivElement);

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
let timerHandle: number | null = null;

function readLayers(): OverlayLayers {
  return {
    words: elLayerWords.checked,
    lines: elLayerLines.checked,
    tables: elLayerTables.checked,
    rules: elLayerRules.checked,
  };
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

function updateEngineBadge(): void {
  elEngineStatus.dataset["state"] = engineState;
  if (engineState === "idle") {
    elEngineStatus.textContent = "엔진 대기 중";
  } else if (engineState === "loading") {
    elEngineStatus.textContent = "엔진 불러오는 중...";
  } else {
    elEngineStatus.textContent = "엔진 준비됨";
  }
}

function stopTimer(): void {
  if (timerHandle !== null) {
    window.clearInterval(timerHandle);
    timerHandle = null;
  }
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
      updateEngineBadge();
      return;
    }
    if (activeJobId === null || data.jobId !== activeJobId) {
      return;
    }
    if (data.kind === "stage") {
      if (data.stage === "loading_engine" && engineState !== "ready") {
        engineState = "loading";
        updateEngineBadge();
      }
      if (status.kind === "running") {
        status = { ...status, stage: data.stage };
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
      status = { kind: "error", image: currentImage, message: data.message };
      renderAll();
    }
  };
  worker.onerror = (event) => {
    stopTimer();
    activeJobId = null;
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
    updateEngineBadge();
  }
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
    elSelectedInfo.textContent = `"${word.text}" (${Math.round(word.confidence * 100)}%)`;
  } else {
    elSelectedInfo.textContent = "";
  }
}

function scrollToWordInOutput(key: string): void {
  const chip = elPlainOutput.querySelector<HTMLSpanElement>(`span[data-key="${key}"]`);
  if (chip !== null) {
    chip.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }
}

function scrollToBoxInOverlay(key: string): void {
  const box = elOverlaySvg.querySelector<SVGRectElement>(`rect[data-key="${key}"]`);
  if (box !== null) {
    box.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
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

function renderOverlay(): void {
  if (currentImage === null || currentPage === null) {
    elOverlaySvg.replaceChildren();
    return;
  }
  const hideOverlayOnMobile = mobileTab === "original";
  elOverlaySvg.style.display = hideOverlayOnMobile ? "none" : "block";
  buildOverlaySvg(
    elOverlaySvg,
    currentPage,
    currentImage.width,
    currentImage.height,
    readLayers(),
    highlightCallbacks,
  );
  applyHighlight();
}

function renderProgress(): void {
  if (status.kind !== "running") {
    elProgressBar.hidden = true;
    return;
  }
  elProgressBar.hidden = false;
  const sec = ((performance.now() - status.startedAt) / 1000).toFixed(1);
  if (status.stage === "loading_engine") {
    elProgressFill.style.width = "35%";
    elProgressText.textContent = `엔진 불러오는 중 (최초 1회 약 15 MiB)... ${sec}초`;
  } else {
    elProgressFill.style.width = "75%";
    elProgressText.textContent = `텍스트와 표 인식 중... ${sec}초`;
  }
}

function setOutputMode(mode: OutputMode): void {
  outputMode = mode;
  elTabPlain.classList.toggle("active", mode === "plain");
  elTabMarkdown.classList.toggle("active", mode === "markdown");
  elPlainOutput.hidden = mode !== "plain";
  elMarkdownOutput.hidden = mode !== "markdown";
}

function setMobileTab(tab: MobileTab): void {
  mobileTab = tab;
  elSplitPanes.dataset["mobileTab"] = tab;
  document.querySelectorAll<HTMLButtonElement>("[data-mobile-tab]").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset["mobileTab"] === tab);
  });
  if (tab === "original") {
    elOverlaySvg.style.display = "none";
  } else {
    elOverlaySvg.style.display = "block";
  }
}

function renderMeta(image: LoadedImage): void {
  elFileName.textContent = image.name;
  const parts: string[] = [`${image.width}x${image.height}px`];
  if (status.kind === "done") {
    const wordCount = status.page.lines.reduce((sum, line) => sum + line.words.length, 0);
    parts.push(`${status.page.lines.length}줄`);
    parts.push(`${wordCount}단어`);
    if (status.page.tables.length > 0) {
      parts.push(`표 ${status.page.tables.length}개`);
    }
    if (status.page.rotation !== 0) {
      parts.push(`회전 ${status.page.rotation}도`);
    }
    if (Math.abs(status.page.skew) >= 0.1) {
      parts.push(`기울기 ${status.page.skew.toFixed(1)}도`);
    }
    parts.push(`${(status.elapsedMs / 1000).toFixed(2)}초`);
  }
  elMetaSummary.textContent = parts.join(" / ");

  if (image.downscaled) {
    elNoticeBar.hidden = false;
    elNoticeBar.textContent = `원본 ${image.originalWidth}x${image.originalHeight}px 이미지를 메모리 보호를 위해 ${image.width}x${image.height}px로 축소해 처리했습니다.`;
  } else {
    elNoticeBar.hidden = true;
    elNoticeBar.textContent = "";
  }
}

function renderAll(): void {
  const showWorkspace =
    status.kind === "running" || status.kind === "done" || (status.kind === "error" && status.image !== null);
  elEmptyView.hidden = showWorkspace;
  elWorkspaceView.hidden = !showWorkspace;
  elBtnNewImage.hidden = !showWorkspace;

  if (!showWorkspace) {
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
  elBtnRerun.hidden = isRunning;
  elBtnCancel.hidden = !isRunning;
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
    elOverlaySvg.replaceChildren();
    elPlainOutput.replaceChildren();
    elMarkdownOutput.replaceChildren();
    const wait = document.createElement("p");
    wait.className = "empty-result";
    wait.textContent = isRunning ? "인식이 끝나면 여기에 결과가 표시됩니다." : "결과가 없습니다.";
    elPlainOutput.appendChild(wait);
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

  const startedAt = performance.now();
  status = { kind: "running", image, stage: engineState === "ready" ? "recognizing" : "loading_engine", startedAt };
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
    options: readOptions(),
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
    status = { kind: "error", image: currentImage, message: "인식을 취소했습니다." };
  } else {
    status = { kind: "idle" };
  }
  renderAll();
}

function buildSampleButtons(): void {
  elSampleGrid.replaceChildren();
  for (const sample of SAMPLES) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "sample-card";
    btn.dataset["sampleId"] = sample.id;

    const thumbWrap = document.createElement("div");
    thumbWrap.className = "sample-thumb-wrap";
    const thumb = document.createElement("img");
    thumb.src = sample.url;
    thumb.alt = sample.label;
    thumbWrap.appendChild(thumb);

    const info = document.createElement("div");
    info.className = "sample-info";
    const title = document.createElement("strong");
    title.textContent = sample.label;
    const desc = document.createElement("span");
    desc.textContent = sample.description;
    info.appendChild(title);
    info.appendChild(desc);

    btn.appendChild(thumbWrap);
    btn.appendChild(info);

    btn.addEventListener("click", async () => {
      try {
        const res = await fetch(sample.url);
        if (!res.ok) {
          throw new Error(`샘플 이미지를 불러오지 못했습니다 (HTTP ${res.status}).`);
        }
        const blob = await res.blob();
        await handleBlob(blob, sample.fileName, sample.dpi);
      } catch (err: unknown) {
        const message = err instanceof Error ? err.message : String(err);
        status = { kind: "error", image: null, message };
        renderAll();
      }
    });

    elSampleGrid.appendChild(btn);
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
  if (file !== undefined && elWorkspaceView.hidden === false) {
    void handleBlob(file, file.name, null);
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
  hoveredKey = null;
  lockedKey = null;
  status = { kind: "idle" };
  renderAll();
});

elOptConf.addEventListener("input", () => {
  const val = Number(elOptConf.value);
  elOptConfVal.textContent = Number.isFinite(val) ? val.toFixed(2) : "0.20";
});

elBtnRerun.addEventListener("click", () => {
  if (currentImage !== null) {
    runOcr(currentImage);
  }
});

elBtnCancel.addEventListener("click", cancelActiveJob);

[elLayerWords, elLayerLines, elLayerTables, elLayerRules].forEach((input) => {
  input.addEventListener("change", renderOverlay);
});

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
    const original = elBtnCopy.textContent;
    elBtnCopy.textContent = "복사됨";
    window.setTimeout(() => {
      elBtnCopy.textContent = original;
    }, 1500);
  } catch {
    elBtnCopy.textContent = "복사 실패";
    window.setTimeout(() => {
      elBtnCopy.textContent = "복사";
    }, 1500);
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

buildSampleButtons();
updateEngineBadge();
renderAll();
