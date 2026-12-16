import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Globe, ImagePlus, Sparkles, Trash2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { getCoverUrl, useLibraryStore } from "../core/libraryStore";
import type { FetchedCoverPreview, MusicBrainzMatch } from "../core/types";

export function MetadataEditorModal() {
  const editorTarget = useLibraryStore((s) => s.editorTarget);
  const coverDir = useLibraryStore((s) => s.coverDir);
  const musicbrainzEnabled = useLibraryStore((s) => s.musicbrainzEnabled);
  const setDesktopSettings = useLibraryStore((s) => s.setDesktopSettings);
  const closeEditor = useLibraryStore((s) => s.closeEditor);
  const updateTrackMetadata = useLibraryStore((s) => s.updateTrackMetadata);
  const updateAlbumMetadata = useLibraryStore((s) => s.updateAlbumMetadata);
  const searchMusicBrainz = useLibraryStore((s) => s.searchMusicBrainz);
  const fetchMusicBrainzCover = useLibraryStore((s) => s.fetchMusicBrainzCover);

  const [title, setTitle] = useState("");
  const [artist, setArtist] = useState("");
  const [albumArtist, setAlbumArtist] = useState("");
  const [album, setAlbum] = useState("");
  const [genre, setGenre] = useState("");
  const [year, setYear] = useState("");
  const [trackNumber, setTrackNumber] = useState("");
  const [discNumber, setDiscNumber] = useState("");

  const [coverImagePath, setCoverImagePath] = useState<string | null>(null);
  const [previewCoverHash, setPreviewCoverHash] = useState<string | null>(null);
  const [removeCover, setRemoveCover] = useState(false);

  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [mbTitle, setMbTitle] = useState("");
  const [mbArtist, setMbArtist] = useState("");
  const [mbAlbum, setMbAlbum] = useState("");
  const [mbSearching, setMbSearching] = useState(false);
  const [mbMatches, setMbMatches] = useState<MusicBrainzMatch[]>([]);
  const [mbStatus, setMbStatus] = useState<string | null>(null);
  const [mbFetchingCoverId, setMbFetchingCoverId] = useState<string | null>(null);

  useEffect(() => {
    if (!editorTarget) return;
    setError(null);
    setMbMatches([]);
    setMbStatus(null);
    setCoverImagePath(null);
    setRemoveCover(false);

    if (editorTarget.type === "track") {
      const t = editorTarget.track;
      setTitle(t.title);
      setArtist(t.artist);
      setAlbumArtist(t.artist);
      setAlbum(t.album);
      setGenre(t.genre ?? "");
      setYear("");
      setTrackNumber(t.track_number ? String(t.track_number) : "");
      setDiscNumber(t.disc_number ? String(t.disc_number) : "");
      setPreviewCoverHash(t.cover_hash);

      setMbTitle(t.title);
      setMbArtist(t.artist === "Unknown Artist" ? "" : t.artist);
      setMbAlbum(
        t.album === "Unknown Album" || t.artist === "Unknown Artist" ? "" : t.album
      );
    } else {
      const { album: al, tracks } = editorTarget.detail;
      const firstTrack = tracks[0];
      setTitle("");
      setArtist("");
      setAlbumArtist(al.artist);
      setAlbum(al.title);
      setGenre(firstTrack?.genre ?? "");
      setYear(al.year ? String(al.year) : "");
      setTrackNumber("");
      setDiscNumber("");
      setPreviewCoverHash(al.cover_hash);

      setMbTitle(firstTrack?.title ?? "");
      setMbArtist(al.artist === "Unknown Artist" ? "" : al.artist);
      setMbAlbum(
        al.title === "Unknown Album" || al.artist === "Unknown Artist" ? "" : al.title
      );
    }
  }, [editorTarget]);

  useEffect(() => {
    if (!editorTarget) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !saving) {
        closeEditor();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [editorTarget, saving, closeEditor]);

  if (!editorTarget) return null;

  const isTrack = editorTarget.type === "track";

  const previewUrl = removeCover ? null : getCoverUrl(coverDir, previewCoverHash, 300);

  const handleChooseCover = async () => {
    const selected = await open({
      multiple: false,
      title: "Select Cover Artwork",
      filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp"] }],
    });
    if (typeof selected === "string" && selected) {
      try {
        const preview = await invoke<FetchedCoverPreview | null>("cmd_stage_cover_preview", {
          filePath: selected,
        });
        if (preview) {
          setCoverImagePath(preview.image_path);
          setPreviewCoverHash(preview.cover_hash);
          setRemoveCover(false);
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      }
    }
  };

  const handleMusicBrainzSearch = async () => {
    if (mbSearching) return;
    setMbSearching(true);
    setMbStatus(null);
    try {
      const results = await searchMusicBrainz(mbTitle, mbArtist, mbAlbum);
      setMbMatches(results);
      if (results.length === 0) {
        setMbStatus("No matching recordings found on MusicBrainz.");
      }
    } catch (err) {
      setMbStatus(err instanceof Error ? err.message : String(err));
    } finally {
      setMbSearching(false);
    }
  };

  const handleApplyMatch = async (match: MusicBrainzMatch) => {
    if (isTrack) {
      setTitle(match.title);
      setArtist(match.artist);
      if (match.track_number) setTrackNumber(String(match.track_number));
    }
    setAlbumArtist(match.artist);
    setAlbum(match.album);
    if (match.genre) setGenre(match.genre);
    if (match.year) setYear(String(match.year));

    if (match.release_mbid || match.release_group_mbid || match.direct_cover_url) {
      setMbFetchingCoverId(match.recording_mbid);
      try {
        const cover = await fetchMusicBrainzCover(
          match.release_mbid,
          match.release_group_mbid,
          match.direct_cover_url
        );
        if (cover) {
          setCoverImagePath(cover.image_path);
          setPreviewCoverHash(cover.cover_hash);
          setRemoveCover(false);
        } else {
          setMbStatus("Metadata filled, but no cover image was available for this release.");
        }
      } catch {
        // Keep metadata even if cover art isn't available.
      } finally {
        setMbFetchingCoverId(null);
      }
    }
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (saving) return;
    setSaving(true);
    setError(null);
    const parsedYear = year.trim() ? Number.parseInt(year.trim(), 10) : null;

    try {
      if (editorTarget.type === "track") {
        await updateTrackMetadata(editorTarget.track.id, {
          title: title.trim() || editorTarget.track.title,
          artist: artist.trim() || "Unknown Artist",
          album_artist: albumArtist.trim() || null,
          album: album.trim() || "Unknown Album",
          genre: genre.trim() || null,
          year: Number.isFinite(parsedYear) ? parsedYear : null,
          track_number: trackNumber.trim() ? Number.parseInt(trackNumber.trim(), 10) : null,
          disc_number: discNumber.trim() ? Number.parseInt(discNumber.trim(), 10) : null,
          cover_image_path: coverImagePath,
          remove_cover: removeCover,
        });
      } else {
        await updateAlbumMetadata(editorTarget.detail.album.id, {
          album: album.trim() || "Unknown Album",
          album_artist: albumArtist.trim() || "Unknown Artist",
          year: Number.isFinite(parsedYear) ? parsedYear : null,
          genre: genre.trim() || null,
          cover_image_path: coverImagePath,
          remove_cover: removeCover,
        });
      }
      closeEditor();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const inputClass =
    "w-full rounded-lg border px-3 py-1.5 text-xs outline-none focus:border-[var(--accent)]";
  const inputStyle = {
    backgroundColor: "var(--bg-canvas)",
    borderColor: "var(--border-subtle)",
    color: "var(--text-primary)",
  };

  return (
    <div className="fixed inset-0 z-[90] flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs">
      <div
        className="animate-panel-in flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border shadow-2xl"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
          color: "var(--text-primary)",
        }}
      >
        <div
          className="flex shrink-0 items-center justify-between border-b px-6 py-4"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div>
            <h2 className="text-base font-semibold">
              {isTrack ? "Edit Track Metadata & Artwork" : "Edit Album Metadata & Artwork"}
            </h2>
            <p className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
              {isTrack
                ? editorTarget.track.path
                : `Updates ${editorTarget.detail.tracks.length} tracks in this album`}
            </p>
          </div>
          <button
            type="button"
            disabled={saving}
            onClick={closeEditor}
            className="rounded-lg p-1.5 opacity-70 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={(e) => void handleSave(e)} className="min-h-0 flex-1 overflow-y-auto p-6">
          <div className="grid grid-cols-1 gap-6 md:grid-cols-[200px_1fr]">
            {/* Cover column */}
            <div className="space-y-3">
              <div
                className="flex aspect-square w-full items-center justify-center overflow-hidden rounded-xl border"
                style={{
                  backgroundColor: "var(--bg-canvas)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                {previewUrl ? (
                  <img
                    src={previewUrl}
                    alt="Cover preview"
                    className="h-full w-full object-cover"
                  />
                ) : (
                  <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
                    No Artwork
                  </span>
                )}
              </div>

              <div className="flex flex-col gap-1.5">
                <button
                  type="button"
                  onClick={() => void handleChooseCover()}
                  className="inline-flex items-center justify-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <ImagePlus className="h-3.5 w-3.5" />
                  Choose Cover...
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setCoverImagePath(null);
                    setPreviewCoverHash(null);
                    setRemoveCover(true);
                  }}
                  className="inline-flex items-center justify-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium opacity-75 hover:bg-[var(--bg-surface-hover)] hover:opacity-100"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Remove Cover
                </button>
              </div>
            </div>

            {/* Metadata fields column */}
            <div className="space-y-3">
              {isTrack && (
                <div>
                  <label
                    className="mb-1 block text-[11px] font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Title
                  </label>
                  <input
                    type="text"
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    className={inputClass}
                    style={inputStyle}
                  />
                </div>
              )}

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {isTrack && (
                  <div>
                    <label
                      className="mb-1 block text-[11px] font-medium"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      Track Artist
                    </label>
                    <input
                      type="text"
                      value={artist}
                      onChange={(e) => setArtist(e.target.value)}
                      className={inputClass}
                      style={inputStyle}
                    />
                  </div>
                )}

                <div className={isTrack ? "" : "sm:col-span-2"}>
                  <label
                    className="mb-1 block text-[11px] font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Album Artist (Main Artist)
                  </label>
                  <input
                    type="text"
                    value={albumArtist}
                    onChange={(e) => setAlbumArtist(e.target.value)}
                    className={inputClass}
                    style={inputStyle}
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label
                    className="mb-1 block text-[11px] font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Album
                  </label>
                  <input
                    type="text"
                    value={album}
                    onChange={(e) => setAlbum(e.target.value)}
                    className={inputClass}
                    style={inputStyle}
                  />
                </div>
                <div>
                  <label
                    className="mb-1 block text-[11px] font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Genre
                  </label>
                  <input
                    type="text"
                    value={genre}
                    onChange={(e) => setGenre(e.target.value)}
                    className={inputClass}
                    style={inputStyle}
                  />
                </div>
              </div>

              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label
                    className="mb-1 block text-[11px] font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Year
                  </label>
                  <input
                    type="number"
                    value={year}
                    onChange={(e) => setYear(e.target.value)}
                    placeholder="2025"
                    className={inputClass}
                    style={inputStyle}
                  />
                </div>

                {isTrack && (
                  <>
                    <div>
                      <label
                        className="mb-1 block text-[11px] font-medium"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        Track #
                      </label>
                      <input
                        type="number"
                        min={1}
                        value={trackNumber}
                        onChange={(e) => setTrackNumber(e.target.value)}
                        className={inputClass}
                        style={inputStyle}
                      />
                    </div>
                    <div>
                      <label
                        className="mb-1 block text-[11px] font-medium"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        Disc #
                      </label>
                      <input
                        type="number"
                        min={1}
                        value={discNumber}
                        onChange={(e) => setDiscNumber(e.target.value)}
                        className={inputClass}
                        style={inputStyle}
                      />
                    </div>
                  </>
                )}
              </div>
            </div>
          </div>

          {/* Opt-in MusicBrainz Lookup (always accessible, toggleable inline or in Settings) */}
          <div
            className="mt-6 rounded-xl border p-4"
            style={{
              backgroundColor: "var(--bg-canvas)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Globe className="h-4 w-4" style={{ color: "var(--accent)" }} />
                <h3 className="text-xs font-semibold">Identify with MusicBrainz</h3>
              </div>
              {musicbrainzEnabled ? (
                <button
                  type="button"
                  disabled={mbSearching}
                  onClick={() => void handleMusicBrainzSearch()}
                  className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
                  style={{ backgroundColor: "var(--accent)" }}
                >
                  <Sparkles className="h-3.5 w-3.5" />
                  {mbSearching ? "Searching..." : "Search MusicBrainz"}
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => void setDesktopSettings({ musicbrainzEnabled: true })}
                  className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium text-white"
                  style={{ backgroundColor: "var(--accent)" }}
                >
                  <Sparkles className="h-3.5 w-3.5" />
                  Enable MusicBrainz Lookup
                </button>
              )}
            </div>

            {!musicbrainzEnabled ? (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                MusicBrainz online lookup is currently disabled. Enable it to search track metadata
                and Cover Art Archive artwork directly here (you can toggle it anytime in Settings).
              </p>
            ) : (
              <>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                  <input
                    type="text"
                    value={mbTitle}
                    onChange={(e) => setMbTitle(e.target.value)}
                    placeholder="Title or keywords (e.g. cinderella mac miller)"
                    className={inputClass}
                    style={inputStyle}
                  />
                  <input
                    type="text"
                    value={mbArtist}
                    onChange={(e) => setMbArtist(e.target.value)}
                    placeholder="Artist (optional)..."
                    className={inputClass}
                    style={inputStyle}
                  />
                  <input
                    type="text"
                    value={mbAlbum}
                    onChange={(e) => setMbAlbum(e.target.value)}
                    placeholder="Album (optional)..."
                    className={inputClass}
                    style={inputStyle}
                  />
                </div>

                {mbStatus && (
                  <p className="mt-2 text-xs" style={{ color: "var(--text-secondary)" }}>
                    {mbStatus}
                  </p>
                )}

                {mbMatches.length > 0 && (
                  <div className="mt-3 max-h-44 space-y-1.5 overflow-y-auto pr-1">
                    {mbMatches.map((m) => (
                      <button
                        key={`${m.recording_mbid}-${m.release_mbid ?? "none"}`}
                        type="button"
                        onClick={() => void handleApplyMatch(m)}
                        className="flex w-full items-center justify-between gap-3 rounded-lg border px-3 py-2 text-left transition-colors hover:bg-[var(--bg-surface-hover)]"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        <div className="min-w-0 flex-1">
                          <div className="truncate text-xs font-medium">{m.title}</div>
                          <div
                            className="truncate text-[11px]"
                            style={{ color: "var(--text-secondary)" }}
                          >
                            {m.artist} · {m.album}
                            {m.year ? ` (${m.year})` : ""}
                          </div>
                        </div>
                        <div className="flex shrink-0 items-center gap-2">
                          {mbFetchingCoverId === m.recording_mbid && (
                            <span className="text-[10px]" style={{ color: "var(--accent)" }}>
                              Fetching cover...
                            </span>
                          )}
                          <span
                            className="rounded px-1.5 py-0.5 text-[10px] font-medium"
                            style={{
                              backgroundColor: "var(--bg-surface)",
                              color: "var(--text-secondary)",
                            }}
                          >
                            {m.source}
                          </span>
                          <span
                            className="rounded px-1.5 py-0.5 text-[10px] font-semibold tabular-nums"
                            style={{
                              backgroundColor: "var(--accent-soft)",
                              color: "var(--accent)",
                            }}
                          >
                            {m.score}%
                          </span>
                        </div>
                      </button>
                    ))}
                  </div>
                )}
              </>
            )}
          </div>

          {error && (
            <p className="mt-4 rounded-lg bg-red-500/10 px-3 py-2 text-xs text-red-400">
              {error}
            </p>
          )}

          <div
            className="mt-6 flex items-center justify-end gap-2.5 border-t pt-4"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <button
              type="button"
              disabled={saving}
              onClick={closeEditor}
              className="rounded-lg border px-4 py-2 text-xs font-medium hover:bg-[var(--bg-surface-hover)]"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={saving}
              className="rounded-lg px-5 py-2 text-xs font-semibold text-white disabled:opacity-50"
              style={{ backgroundColor: "var(--accent)" }}
            >
              {saving ? "Saving Tags..." : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
