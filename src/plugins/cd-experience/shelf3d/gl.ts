// Adapted from WhiteRafalicu/spotify-reimagined (MIT License).
import * as THREE from "three";

export interface ManagedRenderer {
  renderer: THREE.WebGLRenderer;
  present: (() => void) | null;
}

export function createRenderer(
  canvas: HTMLCanvasElement,
  options: THREE.WebGLRendererParameters,
): ManagedRenderer | null {
  try {
    return {
      renderer: new THREE.WebGLRenderer({ canvas, ...options }),
      present: null,
    };
  } catch {
    // Fall through to OffscreenCanvas fallback
  }

  try {
    if (typeof OffscreenCanvas === "undefined") return null;
    const off = new OffscreenCanvas(1, 1);
    const renderer = new THREE.WebGLRenderer({
      canvas: off as unknown as HTMLCanvasElement,
      ...options,
    });
    const blit = canvas.getContext("bitmaprenderer");
    if (!blit) {
      renderer.dispose();
      return null;
    }
    return {
      renderer,
      present: () => blit.transferFromImageBitmap(off.transferToImageBitmap()),
    };
  } catch {
    return null;
  }
}
