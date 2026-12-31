export interface SampleDocument {
  readonly id: string;
  readonly label: string;
  readonly meta: string;
  readonly fileName: string;
  readonly url: string;
  readonly dpi: number;
}

export const SAMPLES: readonly SampleDocument[] = [
  {
    id: "korean",
    label: "한국어 본문",
    meta: "300 DPI",
    fileName: "korean.png",
    url: "/samples/korean.png",
    dpi: 300,
  },
  {
    id: "table",
    label: "논문 표",
    meta: "표 1 \u00b7 300 DPI",
    fileName: "table.png",
    url: "/samples/table.png",
    dpi: 300,
  },
  {
    id: "scan",
    label: "기울어진 스캔",
    meta: "200 DPI",
    fileName: "scan.png",
    url: "/samples/scan.png",
    dpi: 200,
  },
] as const;
