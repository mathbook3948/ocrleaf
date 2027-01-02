export type Locale = "ko" | "en";

const STORAGE_KEY = "ocrleaf.locale";

type Dict = Record<string, string>;

const ko: Dict = {
  // Landing
  heroTitle: "ocrleaf",
  heroLede: "문서 사진을 마크다운으로.",
  chooseFile: "파일 선택",
  dropHint: "PNG, JPG, WebP를 끌어다 놓거나 Ctrl+V로 붙여넣기",
  sec1Label: "미리보기",
  sec1TitleTop: "인식 결과를",
  sec1TitleBottom: "먼저 보세요",
  sec1Desc: "원본과 마크다운을 나란히 두고, 탭을 바꿔 표와 스캔 샘플도 비교합니다.",
  sec2Label: "샘플",
  sec2TitleTop: "샘플로",
  sec2TitleBottom: "바로 시작하기",
  sec2Desc: "마음에 드는 샘플을 고르면 그 자리에서 인식이 시작됩니다.",
  runSample: "이 샘플 인식",
  previewAria: "인식 결과 미리보기",
  samplesAria: "샘플 이미지",
  footerEngine: "Rust OCR 엔진",

  // Samples
  sample_korean_label: "한국어 본문",
  sample_korean_meta: "300 DPI",
  sample_table_label: "논문 표",
  sample_table_meta: "표 1 \u00b7 300 DPI",
  sample_scan_label: "기울어진 스캔",
  sample_scan_meta: "200 DPI",

  // Preview data
  preview_korean_tab: "한국어",
  preview_korean_badge: "21줄",
  preview_table_tab: "표",
  preview_table_badge: "표 1 / 9행",
  preview_scan_tab: "스캔",
  preview_scan_badge: "9줄",
  previewAlt: "{name} 미리보기",

  // Workspace
  backOther: "다른 이미지",
  btnOptions: "옵션",
  btnSettings: "설정",
  settingsAria: "인식 설정",
  labelDpi: "DPI",
  labelMinConf: "최소 신뢰도",
  labelLm: "문맥에 맞게 글자 보정",
  lmHelp: "앞뒤 글자 조합을 함께 보고 결과를 보정합니다. 끄면 조금 빠르지만 오인식이 늘 수 있습니다.",
  labelLayers: "표시 레이어",
  layerWords: "단어",
  layerLines: "줄",
  layerTables: "표",
  layerRules: "규칙선",
  btnCancel: "취소",
  btnRerun: "다시 인식",
  btnCopyPrimary: "텍스트 복사",
  btnRetry: "다시 시도",
  previewImgAlt: "문서 원본",
  viewerToolbar: "뷰어 제어",
  zoomOut: "축소",
  zoomFitTitle: "화면 맞춤",
  zoomFit: "맞춤",
  zoomIn: "확대",
  toggleOverlay: "박스",
  resultViewAria: "결과 보기",
  tabPlain: "텍스트",
  tabMarkdown: "표",
  btnDownload: "다운로드",
  btnCopy: "복사",
  mobileTabsAria: "화면 전환",
  mobOriginal: "원본",
  mobOverlay: "오버레이",
  mobText: "텍스트",
  dropOverlayText: "여기에 놓아 인식",
  sheetTitle: "설정",
  btnClose: "닫기",

  // Dynamic messages
  progressLoading: "엔진 준비 중",
  progressAnalyzing: "문서 분석 중 {s}s",
  workerError: "Worker 실행 중 오류가 발생했습니다.",
  wordCountOne: "1단어",
  wordCount: "{n}단어",
  lineCountOne: "1줄",
  lineCount: "{n}줄",
  tableCountOne: "표 1",
  tableCount: "표 {n}",
  rotation: "회전 {n}°",
  skew: "기울기 {n}°",
  noticeDownscaled: "원본 {ow}{times}{oh}을 {w}{times}{h}으로 축소했습니다.",
  noResult: "결과가 없습니다.",
  canceled: "취소됨.",
  sampleLoadError: "샘플을 불러오지 못했습니다 (HTTP {status}).",
  copied: "복사됨",
  copyFailed: "복사 실패",
  tableHeadingOne: "표 {n} (1행)",
  tableHeading: "표 {n} ({rows}행)",
  lineHeading: "줄 {n}",
  tableDetectedOne: "감지된 표 1개",
  tableDetected: "감지된 표 {n}개",
  noTextFound: "인식된 텍스트가 없습니다.",
  langSwitchAria: "언어",
  previewMdAria: "마크다운 미리보기",
  previewTabsAria: "미리보기 샘플 선택",
  imgLoadFailed: "이미지를 불러오지 못했습니다. PNG, JPEG, WebP 파일인지 확인하세요.",
  imageNoSize: "이미지 크기를 확인할 수 없습니다.",
  canvasUnavailable: "캔버스 2D 컨텍스트를 만들 수 없습니다.",
  engineDownloadFailed: "엔진을 내려받지 못했습니다 (HTTP {status}).",
  engineModuleBad: "엔진 모듈 형식이 맞지 않습니다.",
  ocrResponseFormat: "OCR 응답 형식이 맞지 않습니다.",
  ocrResponseFields: "OCR 응답 필드가 누락되었습니다.",
  lineDataFormat: "줄 데이터 형식이 맞지 않습니다.",
  rulesDataFormat: "규칙선 데이터 형식이 맞지 않습니다.",
  tableDataFormat: "표 데이터 형식이 맞지 않습니다.",
};

const en: Dict = {
  // Landing
  heroTitle: "ocrleaf",
  heroLede: "A document photo, into Markdown.",
  chooseFile: "Choose a file",
  dropHint: "Drop a PNG, JPG or WebP, or paste with Ctrl+V",
  sec1Label: "Preview",
  sec1TitleTop: "See the output",
  sec1TitleBottom: "before you upload",
  sec1Desc: "Compare the original with its Markdown, then switch tabs for the table and scan samples.",
  sec2Label: "Samples",
  sec2TitleTop: "Start with",
  sec2TitleBottom: "a sample",
  sec2Desc: "Pick a sample and recognition starts right away.",
  runSample: "Recognize this sample",
  previewAria: "Recognition preview",
  samplesAria: "Sample images",
  footerEngine: "Rust OCR engine",

  // Samples
  sample_korean_label: "Korean text",
  sample_korean_meta: "300 DPI",
  sample_table_label: "Paper table",
  sample_table_meta: "Table 1 \u00b7 300 DPI",
  sample_scan_label: "Tilted scan",
  sample_scan_meta: "200 DPI",

  // Preview data
  preview_korean_tab: "Korean",
  preview_korean_badge: "21 lines",
  preview_table_tab: "Table",
  preview_table_badge: "Table 1 / 9 rows",
  preview_scan_tab: "Scan",
  preview_scan_badge: "9 lines",
  previewAlt: "Preview of {name}",

  // Workspace
  backOther: "Another image",
  btnOptions: "Options",
  btnSettings: "Settings",
  settingsAria: "Recognition settings",
  labelDpi: "DPI",
  labelMinConf: "Min confidence",
  labelLm: "Correct letters from context",
  lmHelp: "Uses the letters around each word to correct results. Turning it off is a little faster but can misread more.",
  labelLayers: "Overlay layers",
  layerWords: "Words",
  layerLines: "Lines",
  layerTables: "Tables",
  layerRules: "Rules",
  btnCancel: "Cancel",
  btnRerun: "Run again",
  btnCopyPrimary: "Copy text",
  btnRetry: "Try again",
  previewImgAlt: "Original document",
  viewerToolbar: "Viewer controls",
  zoomOut: "Zoom out",
  zoomFitTitle: "Fit to screen",
  zoomFit: "Fit",
  zoomIn: "Zoom in",
  toggleOverlay: "Boxes",
  resultViewAria: "Output view",
  tabPlain: "Text",
  tabMarkdown: "Table",
  btnDownload: "Download",
  btnCopy: "Copy",
  mobileTabsAria: "Switch view",
  mobOriginal: "Original",
  mobOverlay: "Overlay",
  mobText: "Text",
  dropOverlayText: "Drop here to recognize",
  sheetTitle: "Settings",
  btnClose: "Close",

  // Dynamic messages
  progressLoading: "Preparing the engine",
  progressAnalyzing: "Analyzing document {s}s",
  workerError: "Something went wrong while running the worker.",
  wordCountOne: "1 word",
  wordCount: "{n} words",
  lineCountOne: "1 line",
  lineCount: "{n} lines",
  tableCountOne: "1 table",
  tableCount: "{n} tables",
  rotation: "rotated {n}°",
  skew: "skewed {n}°",
  noticeDownscaled: "The original {ow}{times}{oh} was scaled down to {w}{times}{h}.",
  noResult: "No result.",
  canceled: "Cancelled.",
  sampleLoadError: "Could not load the sample (HTTP {status}).",
  copied: "Copied",
  copyFailed: "Copy failed",
  tableHeadingOne: "Table {n} (1 row)",
  tableHeading: "Table {n} ({rows} rows)",
  lineHeading: "Line {n}",
  tableDetectedOne: "1 table detected",
  tableDetected: "{n} tables detected",
  noTextFound: "No text was recognized.",
  langSwitchAria: "Language",
  previewMdAria: "Markdown preview",
  previewTabsAria: "Choose a preview sample",
  imgLoadFailed: "Could not load the image. Check that it is a PNG, JPEG or WebP file.",
  imageNoSize: "Could not read the image size.",
  canvasUnavailable: "Could not create the canvas context.",
  engineDownloadFailed: "Could not download the engine (HTTP {status}).",
  engineModuleBad: "The engine module is not in the expected format.",
  ocrResponseFormat: "Unexpected OCR response format.",
  ocrResponseFields: "The OCR response is missing fields.",
  lineDataFormat: "Unexpected line data format.",
  rulesDataFormat: "Unexpected rule line data format.",
  tableDataFormat: "Unexpected table data format.",
};

const DICT: Record<Locale, Dict> = { ko, en };

let current: Locale = "ko";
const listeners = new Set<() => void>();

function isLocale(value: string | null): value is Locale {
  return value === "ko" || value === "en";
}

function detectLocale(): Locale {
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (isLocale(saved)) {
      return saved;
    }
  } catch {
    // Storage can be unavailable; fall back to the browser language.
  }
  return navigator.language.toLowerCase().startsWith("ko") ? "ko" : "en";
}

export function getLocale(): Locale {
  return current;
}

export function t(key: string, params?: Record<string, string | number>): string {
  const table = DICT[current] ?? DICT.ko;
  let text = table[key] ?? DICT.ko[key] ?? key;
  if (params !== undefined) {
    for (const [name, value] of Object.entries(params)) {
      text = text.replaceAll(`{${name}}`, String(value));
    }
  }
  return text;
}

export function tCount(
  oneKey: string,
  otherKey: string,
  count: number,
  params?: Record<string, string | number>,
): string {
  return t(count === 1 ? oneKey : otherKey, params);
}

export function setWorkerLocale(locale: Locale): void {
  current = locale;
}

export function applyTranslations(root: ParentNode = document): void {
  root.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => {
    const key = el.dataset["i18n"];
    if (key !== undefined) {
      el.textContent = t(key);
    }
  });
  root.querySelectorAll<HTMLElement>("[data-i18n-aria-label]").forEach((el) => {
    const key = el.dataset["i18nAriaLabel"];
    if (key !== undefined) {
      el.setAttribute("aria-label", t(key));
    }
  });
  root.querySelectorAll<HTMLElement>("[data-i18n-title]").forEach((el) => {
    const key = el.dataset["i18nTitle"];
    if (key !== undefined) {
      el.setAttribute("title", t(key));
    }
  });
  root.querySelectorAll<HTMLElement>("[data-i18n-alt]").forEach((el) => {
    const key = el.dataset["i18nAlt"];
    if (key !== undefined) {
      el.setAttribute("alt", t(key));
    }
  });
}

export function setLocale(locale: Locale): void {
  current = locale;
  document.documentElement.lang = locale;
  try {
    window.localStorage.setItem(STORAGE_KEY, locale);
  } catch {
    // Ignore when storage is unavailable.
  }
  applyTranslations();
  listeners.forEach((listener) => listener());
}

export function onLocaleChange(listener: () => void): void {
  listeners.add(listener);
}

export function initI18n(): void {
  current = detectLocale();
  document.documentElement.lang = current;
  applyTranslations();
}
