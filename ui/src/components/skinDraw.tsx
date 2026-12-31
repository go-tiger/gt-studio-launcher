import { useEffect, useRef } from 'react';

export function loadImage(bytes: ArrayBuffer | Uint8Array): Promise<HTMLImageElement> {
  const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: 'image/png' }));
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => {
      URL.revokeObjectURL(url);
      resolve(image);
    };
    image.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error('이미지를 읽지 못했습니다'));
    };
    image.src = url;
  });
}

function drawSkin(canvas: HTMLCanvasElement, image: HTMLImageElement, slim: boolean) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.imageSmoothingEnabled = false;
  const modern = image.height >= 64;
  const part = (sx: number, sy: number, w: number, h: number, dx: number, dy: number, flip = false) => {
    if (flip) {
      ctx.save();
      ctx.translate(dx + w, dy);
      ctx.scale(-1, 1);
      ctx.drawImage(image, sx, sy, w, h, 0, 0, w, h);
      ctx.restore();
    } else {
      ctx.drawImage(image, sx, sy, w, h, dx, dy, w, h);
    }
  };
  const arm = slim ? 3 : 4;
  part(4, 20, 4, 12, 4, 20);
  part(modern ? 20 : 4, modern ? 52 : 20, 4, 12, 8, 20, !modern);
  part(20, 20, 8, 12, 4, 8);
  part(44, 20, arm, 12, 4 - arm, 8);
  part(modern ? 36 : 44, modern ? 52 : 20, arm, 12, 12, 8, !modern);
  part(8, 8, 8, 8, 4, 0);
  if (modern) {
    part(4, 36, 4, 12, 4, 20);
    part(4, 52, 4, 12, 8, 20);
    part(20, 36, 8, 12, 4, 8);
    part(44, 36, arm, 12, 4 - arm, 8);
    part(52, 52, arm, 12, 12, 8);
  }
  part(40, 8, 8, 8, 4, 0);
}

export function SkinCanvas({
  image,
  slim,
  className = 'skin-canvas',
}: {
  image: HTMLImageElement | null;
  slim: boolean;
  className?: string;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    if (ref.current && image) drawSkin(ref.current, image, slim);
  }, [image, slim]);
  return <canvas ref={ref} className={className} width={16} height={32} aria-hidden="true" />;
}

export function CapeCanvas({ image, className = 'cape-canvas' }: { image: HTMLImageElement | null; className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const canvas = ref.current;
    const ctx = canvas?.getContext('2d');
    if (!canvas || !ctx || !image) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(image, 1, 1, 10, 16, 0, 0, 10, 16);
  }, [image]);
  return <canvas ref={ref} className={className} width={10} height={16} aria-hidden="true" />;
}

export function toNumbers(bytes: Uint8Array): number[] {
  return Array.from(bytes);
}
