export interface SampleDocument {
  readonly id: string;
  readonly labelKey: string;
  readonly metaKey: string;
  readonly fileName: string;
  readonly url: string;
  readonly dpi: number;
}

export const SAMPLES: readonly SampleDocument[] = [
  {
    id: "korean",
    labelKey: "sample_korean_label",
    metaKey: "sample_korean_meta",
    fileName: "korean.png",
    url: "/samples/korean.png",
    dpi: 300,
  },
  {
    id: "table",
    labelKey: "sample_table_label",
    metaKey: "sample_table_meta",
    fileName: "table.png",
    url: "/samples/table.png",
    dpi: 300,
  },
  {
    id: "scan",
    labelKey: "sample_scan_label",
    metaKey: "sample_scan_meta",
    fileName: "scan.png",
    url: "/samples/scan.png",
    dpi: 200,
  },
] as const;
