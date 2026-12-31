import type { LoadedImage } from "./types";

export const MAX_LONG_SIDE = 2600;

function loadHtmlImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.decoding = "async";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("이미지를 불러오지 못했습니다. PNG, JPEG, WebP 파일인지 확인하세요."));
    img.src = url;
  });
}

function rgbaToGray(data: Uint8ClampedArray, width: number, height: number): Uint8Array {
  const count = width * height;
  const gray = new Uint8Array(count);
  for (let i = 0; i < count; i += 1) {
    const offset = i * 4;
    const r = data[offset] ?? 255;
    const g = data[offset + 1] ?? 255;
    const b = data[offset + 2] ?? 255;
    const a = (data[offset + 3] ?? 255) / 255;
    const wr = r * a + 255 * (1 - a);
    const wg = g * a + 255 * (1 - a);
    const wb = b * a + 255 * (1 - a);
    gray[i] = Math.round(0.299 * wr + 0.587 * wg + 0.114 * wb);
  }
  return gray;
}

export async function decodeImageBlob(blob: Blob, name: string): Promise<LoadedImage> {
  const rawUrl = URL.createObjectURL(blob);
  let img: HTMLImageElement;
  try {
    img = await loadHtmlImage(rawUrl);
  } catch (err) {
    URL.revokeObjectURL(rawUrl);
    throw err;
  }

  const originalWidth = img.naturalWidth;
  const originalHeight = img.naturalHeight;
  if (originalWidth <= 0 || originalHeight <= 0) {
    URL.revokeObjectURL(rawUrl);
    throw new Error("이미지 크기를 확인할 수 없습니다.");
  }

  const longSide = Math.max(originalWidth, originalHeight);
  const scale = longSide > MAX_LONG_SIDE ? MAX_LONG_SIDE / longSide : 1;
  const downscaled = scale < 1;
  const width = Math.max(1, Math.round(originalWidth * scale));
  const height = Math.max(1, Math.round(originalHeight * scale));

  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (ctx === null) {
    URL.revokeObjectURL(rawUrl);
    throw new Error("캔버스 2D 컨텍스트를 만들 수 없습니다.");
  }
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, width, height);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(img, 0, 0, width, height);

  const imageData = ctx.getImageData(0, 0, width, height);
  const gray = rgbaToGray(imageData.data, width, height);

  return {
    name,
    previewUrl: rawUrl,
    originalWidth,
    originalHeight,
    width,
    height,
    downscaled,
    gray,
  };
}
