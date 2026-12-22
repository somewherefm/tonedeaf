import { getCoverUrl } from "../../../core/libraryStore";

const MAX_CACHED_IMAGES = 256;
const MAX_CONCURRENT = 6;

const imageCache = new Map<string, HTMLImageElement>();
const inflight = new Map<string, Promise<HTMLImageElement | null>>();

let activeLoads = 0;
const queue: (() => void)[] = [];

function runLimited<T>(fn: () => Promise<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const start = () => {
      activeLoads++;
      fn()
        .then(resolve, reject)
        .finally(() => {
          activeLoads--;
          const next = queue.shift();
          if (next) next();
        });
    };
    if (activeLoads < MAX_CONCURRENT) start();
    else queue.push(start);
  });
}

function touchCache(key: string, img: HTMLImageElement) {
  if (imageCache.has(key)) {
    imageCache.delete(key);
  }
  imageCache.set(key, img);
  while (imageCache.size > MAX_CACHED_IMAGES) {
    const oldest = imageCache.keys().next().value;
    if (oldest !== undefined) imageCache.delete(oldest);
    else break;
  }
}

export function getCachedCover(
  coverDir: string | null,
  hash: string | null,
  size: 300 | 800 = 300,
): HTMLImageElement | null {
  if (!coverDir) return null;
  const url = getCoverUrl(coverDir, hash, size);
  if (!url) return null;
  const hit = imageCache.get(url);
  if (hit) {
    touchCache(url, hit);
    return hit;
  }
  return null;
}

export function loadCoverImage(
  coverDir: string | null,
  hash: string | null,
  size: 300 | 800 = 300,
): Promise<HTMLImageElement | null> {
  if (!coverDir) return Promise.resolve(null);
  const url = getCoverUrl(coverDir, hash, size);
  if (!url) return Promise.resolve(null);

  const cached = imageCache.get(url);
  if (cached) {
    touchCache(url, cached);
    return Promise.resolve(cached);
  }

  const existing = inflight.get(url);
  if (existing) return existing;

  const p = runLimited(
    () =>
      new Promise<HTMLImageElement | null>((resolve) => {
        const img = new Image();
        img.crossOrigin = "anonymous";
        img.decoding = "async";
        img.onload = () => {
          touchCache(url, img);
          resolve(img);
        };
        img.onerror = () => resolve(null);
        img.src = url;
      }),
  ).finally(() => {
    inflight.delete(url);
  });

  inflight.set(url, p);
  return p;
}
