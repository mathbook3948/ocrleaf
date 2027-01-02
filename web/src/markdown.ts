import { t, tCount } from "./i18n";
import type { OcrPage, Table } from "./types";

function renderTableElement(table: Table): HTMLTableElement {
  const tableEl = document.createElement("table");
  tableEl.className = "md-table";
  const [head, ...body] = table.rows;
  if (head !== undefined) {
    const thead = document.createElement("thead");
    const tr = document.createElement("tr");
    for (const cell of head) {
      const th = document.createElement("th");
      th.textContent = cell;
      tr.appendChild(th);
    }
    thead.appendChild(tr);
    tableEl.appendChild(thead);
  }
  if (body.length > 0) {
    const tbody = document.createElement("tbody");
    for (const row of body) {
      const tr = document.createElement("tr");
      for (const cell of row) {
        const td = document.createElement("td");
        td.textContent = cell;
        tr.appendChild(td);
      }
      tbody.appendChild(tr);
    }
    tableEl.appendChild(tbody);
  }
  return tableEl;
}

export function renderMarkdownView(container: HTMLElement, page: OcrPage): void {
  container.replaceChildren();

  if (page.tables.length > 0) {
    const previewSection = document.createElement("section");
    previewSection.className = "md-section";

    const previewLabel = document.createElement("h2");
    previewLabel.className = "md-section-label";
    previewLabel.textContent = tCount("tableDetectedOne", "tableDetected", page.tables.length, {
      n: page.tables.length,
    });
    previewSection.appendChild(previewLabel);

    const owner = new Map<number, number>();
    page.tables.forEach((table, tableIndex) => {
      for (const lineIndex of table.lines) {
        owner.set(lineIndex, tableIndex);
      }
    });

    page.lines.forEach((line, lineIndex) => {
      const tableIndex = owner.get(lineIndex);
      if (tableIndex !== undefined) {
        const table = page.tables[tableIndex];
        if (table !== undefined && table.lines[0] === lineIndex) {
          const wrap = document.createElement("div");
          wrap.className = "md-table-wrap";
          wrap.appendChild(renderTableElement(table));
          previewSection.appendChild(wrap);
        }
        return;
      }
      const p = document.createElement("p");
      p.className = "md-paragraph";
      p.textContent = line.text;
      previewSection.appendChild(p);
    });

    container.appendChild(previewSection);
  }

  const rawSection = document.createElement("section");
  rawSection.className = "md-section";

  const rawLabel = document.createElement("h2");
  rawLabel.className = "md-section-label";
  rawLabel.textContent = "Markdown";
  rawSection.appendChild(rawLabel);

  const pre = document.createElement("pre");
  pre.className = "md-raw";
  pre.textContent = page.markdown.length > 0 ? page.markdown : t("noTextFound");
  rawSection.appendChild(pre);

  container.appendChild(rawSection);
}
