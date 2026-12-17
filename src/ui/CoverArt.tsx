import { Disc3 } from "lucide-react";
import { getCoverUrl, useLibraryStore } from "../core/libraryStore";

interface CoverArtProps {
  hash: string | null;
  alt: string;
  size?: 300 | 800;
  className?: string;
}

export function CoverArt({ hash, alt, size = 300, className = "" }: CoverArtProps) {
  const coverDir = useLibraryStore((s) => s.coverDir);
  const src = getCoverUrl(coverDir, hash, size);

  if (!src) {
    return (
      <div
        data-slot="cover-art"
        className={`flex aspect-square w-full items-center justify-center rounded-lg border ${className}`}
        style={{
          backgroundColor: "var(--bg-sidebar)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <Disc3 className="h-1/3 w-1/3 opacity-25" />
      </div>
    );
  }

  return (
    <img
      data-slot="cover-art"
      src={src}
      alt={alt}
      loading="lazy"
      decoding="async"
      className={`aspect-square w-full rounded-lg object-cover ${className}`}
    />
  );
}
