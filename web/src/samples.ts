export interface SampleDocument {
  readonly id: string;
  readonly label: string;
  readonly description: string;
  readonly fileName: string;
  readonly url: string;
  readonly dpi: number;
}

export const SAMPLES: readonly SampleDocument[] = [
  {
    id: "korean",
    label: "한국어 문서",
    description: "명조체 본문 300 DPI",
    fileName: "korean.png",
    url: "/samples/korean.png",
    dpi: 300,
  },
  {
    id: "table",
    label: "표 포함 문서",
    description: "학술 논문 표 300 DPI",
    fileName: "table.png",
    url: "/samples/table.png",
    dpi: 300,
  },
  {
    id: "scan",
    label: "기울어진 스캔",
    description: "회전 및 노이즈 200 DPI",
    fileName: "scan.png",
    url: "/samples/scan.png",
    dpi: 200,
  },
] as const;
