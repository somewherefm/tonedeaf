import {
  AlertTriangle,
  ExternalLink,
  Heart,
  Play,
  Radio,
  Search,
  Square,
  Trash2,
  WifiOff,
} from "lucide-react";
import { useEffect, useState } from "react";
import { usePlayerStore } from "../core/playerStore";
import { usePluginStore } from "../core/pluginStore";
import { useRadioStore } from "../core/radioStore";
import type { RadioFavourite, RadioStation } from "../core/types";

type RadioTab = "browse" | "favourites" | "history";

const QUICK_TAGS = [
  "jazz",
  "lofi",
  "classical",
  "electronic",
  "ambient",
  "rock",
  "city pop",
  "news",
];

function favToStation(fav: RadioFavourite): RadioStation {
  return {
    stationuuid: fav.stationuuid,
    name: fav.name,
    url_resolved: fav.last_url,
    country: fav.country,
    tags: fav.tags,
    favicon: fav.favicon,
    bitrate: fav.bitrate,
    codec: fav.codec,
    votes: 0,
    clickcount: 0,
  };
}

export function RadioView() {
  const [tab, setTab] = useState<RadioTab>("browse");
  const [query, setQuery] = useState("");
  const [activeTag, setActiveTag] = useState("");
  const [browseMode, setBrowseMode] = useState<"topvote" | "topclick">("topvote");

  const offlineMode = usePluginStore((s) => s.networkSettings.offline_mode);
  const setActiveSection = usePlayerStore((s) => s.setActiveSection);

  const active = useRadioStore((s) => s.active);
  const streamState = useRadioStore((s) => s.streamState);
  const activeStation = useRadioStore((s) => s.station);
  const radioError = useRadioStore((s) => s.error);
  const stations = useRadioStore((s) => s.stations);
  const searching = useRadioStore((s) => s.searching);
  const searchError = useRadioStore((s) => s.searchError);
  const favourites = useRadioStore((s) => s.favourites);
  const history = useRadioStore((s) => s.history);

  const searchStations = useRadioStore((s) => s.searchStations);
  const loadTopStations = useRadioStore((s) => s.loadTopStations);
  const playStation = useRadioStore((s) => s.playStation);
  const stopRadio = useRadioStore((s) => s.stopRadio);
  const toggleFavourite = useRadioStore((s) => s.toggleFavourite);
  const clearHistory = useRadioStore((s) => s.clearHistory);

  useEffect(() => {
    if (!offlineMode && stations.length === 0) {
      void loadTopStations(browseMode);
    }
  }, [offlineMode, stations.length, browseMode, loadTopStations]);

  const favSet = new Set(favourites.map((f) => f.stationuuid));

  const runSearch = (nextTag = activeTag, nextMode = browseMode) => {
    void searchStations({
      query: query.trim() || undefined,
      tag: nextTag || undefined,
      mode: nextMode,
    });
  };

  return (
    <div className="flex h-full flex-col overflow-hidden px-8 py-6">
      {/* Header */}
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-3xl font-bold tracking-tight">Online Radio</h2>
          <p className="mt-1 flex items-center gap-2 text-xs" style={{ color: "var(--text-secondary)" }}>
            <span>Powered by Radio-Browser.info community directory.</span>
            <a
              href="https://www.radio-browser.info/about"
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1 underline hover:opacity-80"
              style={{ color: "var(--accent)" }}
            >
              Terms
              <ExternalLink className="h-3 w-3" />
            </a>
          </p>
        </div>

        <div
          className="flex items-center rounded-lg border p-0.5 text-xs font-medium"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {(["browse", "favourites", "history"] as RadioTab[]).map((t) => (
            <button
              key={t}
              type="button"
              onClick={() => setTab(t)}
              className="rounded-md px-3 py-1.5 capitalize transition-colors"
              style={{
                backgroundColor: tab === t ? "var(--accent)" : "transparent",
                color: tab === t ? "var(--accent-foreground)" : "var(--text-secondary)",
              }}
            >
              {t === "favourites"
                ? `Favourites (${favourites.length})`
                : t === "history"
                ? `History (${history.length})`
                : "Browse"}
            </button>
          ))}
        </div>
      </div>

      {offlineMode && (
        <div
          className="mb-4 flex items-center justify-between gap-3 rounded-xl border px-4 py-3 text-xs"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--accent)",
          }}
        >
          <div className="flex items-center gap-2.5">
            <WifiOff className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
            <span>
              <strong>Offline Mode is enabled.</strong> Disable Offline Mode in Settings to search or stream live stations.
            </span>
          </div>
          <button
            type="button"
            onClick={() => setActiveSection("settings")}
            className="shrink-0 rounded-lg px-3 py-1 font-semibold"
            style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
          >
            Open Settings
          </button>
        </div>
      )}

      {(radioError || searchError) && (
        <div
          className="mb-3 flex items-center gap-2 rounded-lg border px-3 py-2 text-xs"
          style={{
            borderColor: "color-mix(in srgb, var(--status-error) 45%, transparent)",
            backgroundColor: "color-mix(in srgb, var(--status-error) 12%, transparent)",
            color: "var(--status-error)",
          }}
        >
          <AlertTriangle className="h-4 w-4 shrink-0" />
          <span>{radioError || searchError}</span>
        </div>
      )}

      {tab === "browse" && (
        <>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              runSearch();
            }}
            className="mb-3 flex flex-wrap items-center gap-2"
          >
            <div
              className="flex min-w-[220px] flex-1 items-center gap-2 rounded-lg border px-3 py-1.5"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              <Search className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search stations by name..."
                className="w-full bg-transparent text-xs outline-none"
              />
            </div>
            <button
              type="submit"
              disabled={searching || offlineMode}
              className="rounded-lg px-4 py-1.5 text-xs font-semibold disabled:opacity-40"
              style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
            >
              {searching ? "Searching..." : "Search"}
            </button>
            <button
              type="button"
              disabled={searching || offlineMode}
              onClick={() => {
                const next = browseMode === "topvote" ? "topclick" : "topvote";
                setBrowseMode(next);
                runSearch(activeTag, next);
              }}
              className="rounded-lg border px-3 py-1.5 text-xs font-medium disabled:opacity-40"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
              }}
            >
              Sort: {browseMode === "topvote" ? "Top Voted" : "Most Played"}
            </button>
          </form>

          <div className="mb-4 flex flex-wrap gap-1.5">
            {QUICK_TAGS.map((t) => {
              const selected = activeTag === t;
              return (
                <button
                  key={t}
                  type="button"
                  disabled={offlineMode}
                  onClick={() => {
                    const nextTag = selected ? "" : t;
                    setActiveTag(nextTag);
                    runSearch(nextTag, browseMode);
                  }}
                  className="rounded-full border px-2.5 py-0.5 text-[11px] capitalize transition-colors disabled:opacity-40"
                  style={{
                    borderColor: selected ? "var(--accent)" : "var(--border-subtle)",
                    backgroundColor: selected ? "var(--accent-soft)" : "var(--bg-surface)",
                    color: selected ? "var(--accent)" : "var(--text-secondary)",
                  }}
                >
                  {t}
                </button>
              );
            })}
          </div>

          <div className="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
            {stations.length === 0 ? (
              <div className="flex h-48 items-center justify-center text-xs" style={{ color: "var(--text-secondary)" }}>
                {searching ? "Loading stations..." : "No stations loaded."}
              </div>
            ) : (
              stations.map((stn) => {
                const isCurrent =
                  active && activeStation?.stationuuid === stn.stationuuid;
                const isFav = favSet.has(stn.stationuuid);
                return (
                  <div
                    key={stn.stationuuid}
                    className="flex items-center gap-3 rounded-lg border px-3 py-2 transition-colors hover:bg-[var(--bg-surface-hover)]"
                    style={{
                      borderColor: isCurrent ? "var(--accent)" : "var(--border-subtle)",
                      backgroundColor: isCurrent ? "var(--accent-soft)" : "var(--bg-surface)",
                    }}
                  >
                    <button
                      type="button"
                      disabled={offlineMode}
                      onClick={() =>
                        isCurrent ? void stopRadio() : void playStation(stn)
                      }
                      className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full disabled:opacity-40"
                      style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
                      title={isCurrent ? "Stop stream" : "Play station"}
                    >
                      {isCurrent ? (
                        <Square className="h-3.5 w-3.5 fill-current" />
                      ) : (
                        <Play className="h-3.5 w-3.5 translate-x-[1px] fill-current" />
                      )}
                    </button>

                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-sm font-medium">{stn.name}</span>
                        {isCurrent && (
                          <span
                            className="rounded px-1.5 py-0.5 text-[10px] font-bold uppercase"
                            style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
                          >
                            {streamState === "buffering" || streamState === "connecting"
                              ? "Buffering..."
                              : streamState === "reconnecting"
                              ? "Reconnecting..."
                              : "LIVE"}
                          </span>
                        )}
                      </div>
                      <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
                        {[stn.country || "Global", stn.tags]
                          .filter(Boolean)
                          .join(" · ")}
                      </p>
                    </div>

                    <div
                      className="hidden items-center gap-2 text-[11px] tabular-nums sm:flex"
                      style={{ color: "var(--text-secondary)" }}
                    >
                      {stn.codec && (
                        <span className="rounded border px-1.5 py-0.5" style={{ borderColor: "var(--border-subtle)" }}>
                          {stn.codec}
                        </span>
                      )}
                      {stn.bitrate > 0 && <span>{stn.bitrate} kbps</span>}
                    </div>

                    <button
                      type="button"
                      onClick={() => void toggleFavourite(stn)}
                      className="p-1.5 transition-opacity hover:opacity-100"
                      title={isFav ? "Remove from Radio Favourites" : "Add to Radio Favourites"}
                    >
                      <Heart
                        className="h-4 w-4"
                        style={{
                          color: isFav ? "var(--accent)" : "var(--text-secondary)",
                          fill: isFav ? "var(--accent)" : "none",
                        }}
                      />
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </>
      )}

      {tab === "favourites" && (
        <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
          {favourites.length === 0 ? (
            <div className="flex h-48 flex-col items-center justify-center gap-2 text-xs" style={{ color: "var(--text-secondary)" }}>
              <Radio className="h-6 w-6 opacity-40" />
              <span>No favourite stations yet. Click the heart on any station in Browse.</span>
            </div>
          ) : (
            favourites.map((fav) => {
              const stn = favToStation(fav);
              const isCurrent =
                active && activeStation?.stationuuid === fav.stationuuid;
              return (
                <div
                  key={fav.stationuuid}
                  className="flex items-center gap-3 rounded-lg border px-3 py-2"
                  style={{
                    borderColor: isCurrent ? "var(--accent)" : "var(--border-subtle)",
                    backgroundColor: isCurrent ? "var(--accent-soft)" : "var(--bg-surface)",
                  }}
                >
                  <button
                    type="button"
                    disabled={offlineMode}
                    onClick={() =>
                      isCurrent ? void stopRadio() : void playStation(stn)
                    }
                    className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full disabled:opacity-40"
                    style={{ backgroundColor: "var(--accent)", color: "var(--accent-foreground)" }}
                  >
                    {isCurrent ? (
                      <Square className="h-3.5 w-3.5 fill-current" />
                    ) : (
                      <Play className="h-3.5 w-3.5 translate-x-[1px] fill-current" />
                    )}
                  </button>
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-sm font-medium">{fav.name}</span>
                      {fav.unavailable && (
                        <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-400">
                          Station no longer available
                        </span>
                      )}
                    </div>
                    <p className="truncate text-xs" style={{ color: "var(--text-secondary)" }}>
                      {[fav.country || "Global", fav.codec, fav.bitrate > 0 ? `${fav.bitrate} kbps` : ""]
                        .filter(Boolean)
                        .join(" · ")}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => void toggleFavourite(stn)}
                    className="rounded p-1.5 text-red-400 hover:bg-red-500/10"
                    title="Remove favourite"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              );
            })
          )}
        </div>
      )}

      {tab === "history" && (
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="mb-2 flex items-center justify-between text-xs" style={{ color: "var(--text-secondary)" }}>
            <span>Radio history is isolated from your local Listening Statistics.</span>
            {history.length > 0 && (
              <button
                type="button"
                onClick={() => void clearHistory()}
                className="rounded border px-2.5 py-1 hover:text-[var(--text-primary)]"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                Clear History
              </button>
            )}
          </div>
          <div className="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
            {history.length === 0 ? (
              <div className="flex h-48 items-center justify-center text-xs" style={{ color: "var(--text-secondary)" }}>
                No radio stations played yet.
              </div>
            ) : (
              history.map((entry) => (
                <div
                  key={entry.id}
                  className="flex items-center justify-between gap-3 rounded-lg border px-3 py-2 text-xs"
                  style={{
                    borderColor: "var(--border-subtle)",
                    backgroundColor: "var(--bg-surface)",
                  }}
                >
                  <div className="min-w-0 flex-1">
                    <div className="truncate font-medium">{entry.name}</div>
                    <div className="truncate" style={{ color: "var(--text-secondary)" }}>
                      {entry.country || "Global"}
                      {entry.stream_title ? ` · ${entry.stream_title}` : ""}
                    </div>
                  </div>
                  <span className="shrink-0 tabular-nums" style={{ color: "var(--text-secondary)" }}>
                    {new Date(entry.played_at * 1000).toLocaleString()}
                  </span>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
}
