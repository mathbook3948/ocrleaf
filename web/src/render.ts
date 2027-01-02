import { t, tCount } from "./i18n";
import { renderMarkdownView } from "./markdown";
import type { OcrPage, OverlayLayers, Word } from "./types";

const SVG_NS = "http://www.w3.org/2000/svg";

export type ConfidenceTier = "normal" | "low";

export function confidenceTier(confidence: number): ConfidenceTier {
  if (confidence < 0.5) {
    return "low";
  }
  return "normal";
}

export function wordKey(lineIndex: number, wordIndex: number): string {
  return `${lineIndex}:${wordIndex}`;
}

export interface OverlayCallbacks {
  readonly onHoverWord: (key: string | null) => void;
  readonly onClickWord: (key: string) => void;
}

export function buildOverlaySvg(
  svg: SVGSVGElement,
  page: OcrPage,
  width: number,
  height: number,
  layers: OverlayLayers,
  callbacks: OverlayCallbacks,
): void {
  svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
  svg.replaceChildren();

  const unit = Math.max(1, Math.max(width, height) / 900);

  if (layers.rules) {
    const rulesGroup = document.createElementNS(SVG_NS, "g");
    rulesGroup.setAttribute("class", "layer-rules");
    for (const rule of page.rules) {
      const line = document.createElementNS(SVG_NS, "line");
      line.setAttribute("x1", String(rule.x0));
      line.setAttribute("y1", String(rule.y0));
      line.setAttribute("x2", String(rule.x1));
      line.setAttribute("y2", String(rule.y1));
      line.setAttribute("stroke-width", String(unit));
      rulesGroup.appendChild(line);
    }
    svg.appendChild(rulesGroup);
  }

  if (layers.tables) {
    const tablesGroup = document.createElementNS(SVG_NS, "g");
    tablesGroup.setAttribute("class", "layer-tables");
    page.tables.forEach((table, index) => {
      const rect = document.createElementNS(SVG_NS, "rect");
      rect.setAttribute("x", String(table.bounds.x0));
      rect.setAttribute("y", String(table.bounds.y0));
      rect.setAttribute("width", String(Math.max(1, table.bounds.x1 - table.bounds.x0)));
      rect.setAttribute("height", String(Math.max(1, table.bounds.y1 - table.bounds.y0)));
      rect.setAttribute("stroke-width", String(unit));
      rect.setAttribute("stroke-dasharray", `${unit * 4} ${unit * 3}`);
      const title = document.createElementNS(SVG_NS, "title");
      title.textContent = tCount("tableHeadingOne", "tableHeading", table.rows.length, {
        n: index + 1,
        rows: table.rows.length,
      });
      rect.appendChild(title);
      tablesGroup.appendChild(rect);
    });
    svg.appendChild(tablesGroup);
  }

  if (layers.lines) {
    const linesGroup = document.createElementNS(SVG_NS, "g");
    linesGroup.setAttribute("class", "layer-lines");
    page.lines.forEach((line, lineIndex) => {
      const rect = document.createElementNS(SVG_NS, "rect");
      rect.setAttribute("x", String(line.bounds.x0));
      rect.setAttribute("y", String(line.bounds.y0));
      rect.setAttribute("width", String(Math.max(1, line.bounds.x1 - line.bounds.x0)));
      rect.setAttribute("height", String(Math.max(1, line.bounds.y1 - line.bounds.y0)));
      rect.setAttribute("stroke-width", String(unit));
      rect.dataset["line"] = String(lineIndex);
      const title = document.createElementNS(SVG_NS, "title");
      title.textContent = t("lineHeading", { n: lineIndex + 1 });
      rect.appendChild(title);
      linesGroup.appendChild(rect);
    });
    svg.appendChild(linesGroup);
  }

  if (layers.words) {
    const wordsGroup = document.createElementNS(SVG_NS, "g");
    wordsGroup.setAttribute("class", "layer-words");
    page.lines.forEach((line, lineIndex) => {
      line.words.forEach((word: Word, wordIndex: number) => {
        const key = wordKey(lineIndex, wordIndex);
        const tier = confidenceTier(word.confidence);
        const rect = document.createElementNS(SVG_NS, "rect");
        rect.setAttribute("x", String(word.bounds.x0));
        rect.setAttribute("y", String(word.bounds.y0));
        rect.setAttribute("width", String(Math.max(1, word.bounds.x1 - word.bounds.x0)));
        rect.setAttribute("height", String(Math.max(1, word.bounds.y1 - word.bounds.y0)));
        rect.setAttribute("stroke-width", String(unit));
        if (tier === "low") {
          rect.setAttribute("stroke-dasharray", `${unit * 3} ${unit * 2}`);
        }
        rect.setAttribute("class", `word-box conf-${tier}`);
        rect.dataset["key"] = key;
        const pct = Math.round(word.confidence * 100);
        const title = document.createElementNS(SVG_NS, "title");
        title.textContent = `${word.text} ${pct}%`;
        rect.appendChild(title);
        rect.addEventListener("mouseenter", () => callbacks.onHoverWord(key));
        rect.addEventListener("mouseleave", () => callbacks.onHoverWord(null));
        rect.addEventListener("click", (event) => {
          event.stopPropagation();
          callbacks.onClickWord(key);
        });
        wordsGroup.appendChild(rect);
      });
    });
    svg.appendChild(wordsGroup);
  }
}

export function buildPlainTextView(
  container: HTMLElement,
  page: OcrPage,
  callbacks: OverlayCallbacks,
): void {
  container.replaceChildren();
  if (page.lines.length === 0) {
    const empty = document.createElement("p");
    empty.className = "empty-result";
    empty.textContent = t("noTextFound");
    container.appendChild(empty);
    return;
  }

  const list = document.createElement("div");
  list.className = "plain-lines";
  page.lines.forEach((line, lineIndex) => {
    const row = document.createElement("div");
    row.className = "plain-line";
    row.dataset["line"] = String(lineIndex);

    const num = document.createElement("span");
    num.className = "line-no";
    num.textContent = String(lineIndex + 1);
    row.appendChild(num);

    const content = document.createElement("div");
    content.className = "line-words";

    if (line.words.length === 0) {
      content.textContent = line.text;
    } else {
      line.words.forEach((word, wordIndex) => {
        if (wordIndex > 0) {
          content.appendChild(document.createTextNode(" "));
        }
        const key = wordKey(lineIndex, wordIndex);
        const tier = confidenceTier(word.confidence);
        const span = document.createElement("span");
        span.className = `word-chip conf-${tier}`;
        span.dataset["key"] = key;
        span.setAttribute("role", "button");
        span.tabIndex = 0;
        span.setAttribute("aria-pressed", "false");
        span.textContent = word.text;
        span.title = `${Math.round(word.confidence * 100)}%`;
        span.addEventListener("mouseenter", () => callbacks.onHoverWord(key));
        span.addEventListener("mouseleave", () => callbacks.onHoverWord(null));
        span.addEventListener("focus", () => callbacks.onHoverWord(key));
        span.addEventListener("blur", () => callbacks.onHoverWord(null));
        span.addEventListener("click", () => callbacks.onClickWord(key));
        span.addEventListener("keydown", (event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            callbacks.onClickWord(key);
          }
        });
        content.appendChild(span);
      });
    }

    row.appendChild(content);
    list.appendChild(row);
  });

  container.appendChild(list);
}

export function renderOutputPane(
  plainContainer: HTMLElement,
  markdownContainer: HTMLElement,
  page: OcrPage,
  callbacks: OverlayCallbacks,
): void {
  buildPlainTextView(plainContainer, page, callbacks);
  renderMarkdownView(markdownContainer, page);
}
