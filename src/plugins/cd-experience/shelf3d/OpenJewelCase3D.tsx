// Real single-case 3D hinged glass-refracting jewel case modal.
// Adapted from WhiteRafalicu/spotify-reimagined (MIT License) & Ann Nguyen's cd-case.
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft, ChevronLeft, ChevronRight, ExternalLink } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { useLibraryStore } from "../../../core/libraryStore";
import { usePlayerStore } from "../../../core/playerStore";
import { useThemeStore } from "../../../core/themeStore";
import type { AlbumDetail, AlbumSummary } from "../../../core/types";
import {
  type BookletLayout,
  type BookletTab,
  controlAt,
  drawBooklet,
  tabAt,
} from "./booklet";
import { CASE, HALF, HINGE, discGeometry, lidGeometry, trayGeometry } from "./caseGeometry";
import { loadCoverImage } from "./coverLoader";
import { createRenderer } from "./gl";
import {
  BOOKLET_FRAG,
  BOOKLET_VERT,
  COPY_FRAG,
  DISC_FRAG,
  DISC_VERT,
  ROD_FRAG,
  ROD_VERT,
  ROOM_BAKE_FRAG,
  SCREEN_VERT,
  SHEET_FRAG,
  SHEET_VERT,
} from "./shaders";

interface OpenJewelCase3DProps {
  album: AlbumSummary;
  onClose: () => void;
  onOpenAlbumPage: (albumId: number) => void;
  onPrev?: () => void;
  onNext?: () => void;
}

const IOR = 1.59;
const ABSORB = new THREE.Vector3(0.0042, 0.003, 0.0026);
const ROOM_SIZE = 256;
const BOOK_HALF = 66;
const BOOK_Z = 2.55;
const OPEN_ANGLE = 3.05;
const OPEN_DURATION = 1.05;

const clamp = (x: number, a: number, b: number) => Math.min(b, Math.max(a, x));
const easeOutCubic = (t: number) => 1 - Math.pow(1 - t, 3);

export function OpenJewelCase3D({
  album,
  onClose,
  onOpenAlbumPage,
  onPrev,
  onNext,
}: OpenJewelCase3DProps) {
  const coverDir = useLibraryStore((s) => s.coverDir);
  const allTracks = useLibraryStore((s) => s.tracks);
  const currentAccent = useThemeStore((s) => s.currentAccent);

  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const shuffleEnabled = usePlayerStore((s) => s.shuffleEnabled);
  const repeatMode = usePlayerStore((s) => s.repeatMode);

  const [detail, setDetail] = useState<AlbumDetail>(() => ({
    album,
    tracks: allTracks
      .filter((t) => t.album_id === album.id)
      .sort(
        (a, b) =>
          (a.disc_number ?? 1) - (b.disc_number ?? 1) ||
          (a.track_number ?? 0) - (b.track_number ?? 0),
      ),
  }));

  useEffect(() => {
    let active = true;
    invoke<AlbumDetail>("cmd_get_album_detail", { albumId: album.id })
      .then((res) => {
        if (active && res) setDetail(res);
      })
      .catch(() => {
        // Fallback already populated from library store
      });
    return () => {
      active = false;
    };
  }, [album.id]);

  // Keep fresh playback refs for the WebGL animation loop without rebuilding the scene
  const playbackRef = useRef({
    currentTrack,
    isPlaying,
    shuffleEnabled,
    repeatMode,
    accent: currentAccent?.dark_hex ?? "#fb7185",
  });
  playbackRef.current = {
    currentTrack,
    isPlaying,
    shuffleEnabled,
    repeatMode,
    accent: currentAccent?.dark_hex ?? "#fb7185",
  };

  const detailRef = useRef(detail);
  detailRef.current = detail;
  const redrawBookletRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    redrawBookletRef.current?.();
  }, [detail, currentTrack?.id, isPlaying, shuffleEnabled, repeatMode, currentAccent?.dark_hex]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowLeft" && onPrev) onPrev();
      else if (e.key === "ArrowRight" && onNext) onNext();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, onPrev, onNext]);

  const hostRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const host = hostRef.current;
    const canvas = canvasRef.current;
    if (!host || !canvas) return;

    const managed = createRenderer(canvas, {
      antialias: true,
      alpha: true,
      powerPreference: "high-performance",
    });
    if (!managed) return;
    const { renderer, present } = managed;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.0;

    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(28, 1, 10, 2000);
    camera.position.set(0, 0, 560);

    const disposables: { dispose: () => void }[] = [];
    const track = <T extends { dispose: () => void }>(d: T): T => {
      disposables.push(d);
      return d;
    };

    // Bake the studio cubemap used by glass refraction/reflection shaders
    const roomTarget = track(
      new THREE.WebGLCubeRenderTarget(ROOM_SIZE, {
        type: THREE.HalfFloatType,
        generateMipmaps: true,
        minFilter: THREE.LinearMipmapLinearFilter,
      }),
    );
    const bakeScene = new THREE.Scene();
    const bakeCam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
    const bakeGeo = track(new THREE.PlaneGeometry(2, 2));
    const bakeMat = track(
      new THREE.ShaderMaterial({
        vertexShader: SCREEN_VERT,
        fragmentShader: ROOM_BAKE_FRAG,
        uniforms: {
          uFace: { value: 0 },
          uSize: { value: ROOM_SIZE },
        },
        depthTest: false,
        depthWrite: false,
      }),
    );
    bakeScene.add(new THREE.Mesh(bakeGeo, bakeMat));
    for (let f = 0; f < 6; f++) {
      bakeMat.uniforms.uFace.value = f;
      renderer.setRenderTarget(roomTarget, f);
      renderer.render(bakeScene, bakeCam);
    }
    renderer.setRenderTarget(null);

    // Behind-glass offscreen buffer for refracting the disc & booklet through the polycarbonate lid
    const behindTarget = track(
      new THREE.WebGLRenderTarget(1, 1, {
        minFilter: THREE.LinearFilter,
        magFilter: THREE.LinearFilter,
        type: THREE.HalfFloatType,
      }),
    );
    const copyScene = new THREE.Scene();
    const copyMat = track(
      new THREE.ShaderMaterial({
        vertexShader: SCREEN_VERT,
        fragmentShader: COPY_FRAG,
        uniforms: { tDiffuse: { value: null } },
        depthTest: false,
        depthWrite: false,
      }),
    );
    copyScene.add(new THREE.Mesh(bakeGeo, copyMat));
    void copyScene;

    const glassUniforms = () => ({
      uBehind: { value: behindTarget.texture },
      uRoom: { value: roomTarget.texture },
      uRoomSize: { value: ROOM_SIZE },
      uProj: { value: camera.projectionMatrix },
      uDepth: { value: 14.0 },
      uIor: { value: IOR },
      uAbsorb: { value: ABSORB },
      uTint: { value: new THREE.Vector3(1, 1, 1) },
      uResolution: { value: new THREE.Vector2(1, 1) },
      uLight: { value: new THREE.Vector3(-0.3, 0.48, 1).normalize() },
    });

    const rodMat = track(
      new THREE.ShaderMaterial({
        vertexShader: ROD_VERT,
        fragmentShader: ROD_FRAG,
        uniforms: glassUniforms(),
        transparent: true,
        depthWrite: false,
      }),
    );
    const sheetMat = track(
      new THREE.ShaderMaterial({
        vertexShader: SHEET_VERT,
        fragmentShader: SHEET_FRAG,
        uniforms: glassUniforms(),
        transparent: true,
        depthWrite: false,
        side: THREE.DoubleSide,
      }),
    );

    const caseRoot = new THREE.Group();
    scene.add(caseRoot);

    const trayGroup = new THREE.Group();
    caseRoot.add(trayGroup);

    const lidPivot = new THREE.Group();
    lidPivot.position.set(HINGE.x, 0, HINGE.z);
    caseRoot.add(lidPivot);
    const lidInner = new THREE.Group();
    lidInner.position.set(-HINGE.x, 0, -HINGE.z);
    lidPivot.add(lidInner);

    // Build real jewel case geometry from caseGeometry.ts
    const trayParts = trayGeometry();
    const lidParts = lidGeometry();
    const discGeo = track(discGeometry());

    const opaqueGroup = new THREE.Group();
    const glassGroup = new THREE.Group();
    void opaqueGroup;
    void glassGroup;

    const glassMeshes: THREE.Mesh[] = [];
    const addPart = (
      parent: THREE.Group,
      geo: THREE.BufferGeometry | null | undefined,
      mat: THREE.Material,
      isGlass = false,
    ) => {
      if (!geo) return null;
      track(geo);
      const m = new THREE.Mesh(geo, mat);
      parent.add(m);
      if (isGlass) glassMeshes.push(m);
      return m;
    };

    addPart(trayGroup, trayParts.rods, rodMat, true);
    addPart(trayGroup, trayParts.sheets, sheetMat, true);
    addPart(lidInner, lidParts.rods, rodMat, true);
    addPart(lidInner, lidParts.sheets, sheetMat, true);

    // Tray dark matte backing plate so the jewel case feels grounded
    const backPlateGeo = track(new THREE.PlaneGeometry(CASE - 4, CASE - 4));
    const backPlateMat = track(
      new THREE.MeshBasicMaterial({ color: 0x0b0c10, side: THREE.DoubleSide }),
    );
    const backPlate = new THREE.Mesh(backPlateGeo, backPlateMat);
    backPlate.position.set(0, 0, -5.6);
    trayGroup.add(backPlate);

    // Spinning printed CD in the tray
    const coverCanvas = document.createElement("canvas");
    coverCanvas.width = 512;
    coverCanvas.height = 512;
    const cg = coverCanvas.getContext("2d")!;
    cg.fillStyle = "#1f2026";
    cg.fillRect(0, 0, 512, 512);
    const coverTex = track(new THREE.CanvasTexture(coverCanvas));
    coverTex.colorSpace = THREE.SRGBColorSpace;

    const discMat = track(
      new THREE.ShaderMaterial({
        vertexShader: DISC_VERT,
        fragmentShader: DISC_FRAG,
        uniforms: {
          uArt: { value: coverTex },
          uHasArt: { value: 0 },
          uRoom: { value: roomTarget.texture },
          uRoomSize: { value: ROOM_SIZE },
          uLight: { value: new THREE.Vector3(-0.3, 0.48, 1).normalize() },
          uSpin: { value: 0 },
        },
        side: THREE.DoubleSide,
      }),
    );
    const discMesh = new THREE.Mesh(discGeo, discMat);
    discMesh.position.set(0, 0, -1.2);
    trayGroup.add(discMesh);

    // Inside booklet canvas mesh (attached to lid so it swings open with it!)
    const bookletCanvas = document.createElement("canvas");
    bookletCanvas.width = 1024;
    bookletCanvas.height = 1024;
    const bookletTex = track(new THREE.CanvasTexture(bookletCanvas));
    bookletTex.colorSpace = THREE.SRGBColorSpace;
    bookletTex.flipY = true;

    let currentTab: BookletTab = "tracks";
    let hoverRow = -1;
    let hoverControl: string | null = null;
    let hoverTab: BookletTab | null = null;
    let bookletScroll = 0;
    let bookletLayoutRef: BookletLayout | null = null;

    const redrawBooklet = () => {
      const pb = playbackRef.current;
      const d = detailRef.current;
      const live = pb.currentTrack?.album_id === d.album.id;
      bookletLayoutRef = drawBooklet(
        bookletCanvas,
        d,
        {
          playing: pb.isPlaying,
          live,
          shuffle: pb.shuffleEnabled,
          repeatMode: pb.repeatMode,
          activeTrackId: live ? pb.currentTrack?.id ?? null : null,
          accent: pb.accent,
        },
        {
          tab: currentTab,
          hoverRow,
          hoverControl,
          hoverTab,
          scroll: bookletScroll,
        },
      );
      bookletTex.needsUpdate = true;
    };
    redrawBookletRef.current = redrawBooklet;
    redrawBooklet();

    const bookletGeo = track(new THREE.PlaneGeometry(BOOK_HALF * 2, BOOK_HALF * 2));
    const bookletMat = track(
      new THREE.ShaderMaterial({
        vertexShader: BOOKLET_VERT,
        fragmentShader: BOOKLET_FRAG,
        uniforms: {
          uPage: { value: bookletTex },
          uCover: { value: coverTex },
          uRoom: { value: roomTarget.texture },
          uRoomSize: { value: ROOM_SIZE },
        },
        side: THREE.DoubleSide,
      }),
    );
    const bookletMesh = new THREE.Mesh(bookletGeo, bookletMat);
    bookletMesh.position.set(0, 0, BOOK_Z);
    lidInner.add(bookletMesh);

    // Load high-res cover art for both the disc label and booklet front cover
    let disposed = false;
    void loadCoverImage(coverDir, album.cover_hash, 800).then((img) => {
      if (disposed || !img) return;
      cg.drawImage(img, 0, 0, 512, 512);
      coverTex.needsUpdate = true;
      discMat.uniforms.uHasArt.value = 1;
    });

    // Animation & orbit state
    let openElapsed = 0;
    let spinAngle = 0;
    let spinSpeed = 0;
    let dragYaw = 0;
    let dragPitch = -0.06;
    let targetYaw = 0;
    let targetPitch = -0.06;
    let dragging = false;
    let movedDist = 0;
    let lastPX = 0;
    let lastPY = 0;
    let rafId = 0;
    let lastTs = 0;

    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2();

    const resize = () => {
      const rect = host.getBoundingClientRect();
      const w = Math.max(300, Math.round(rect.width));
      const h = Math.max(260, Math.round(rect.height));
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      renderer.setSize(w, h, false);
      behindTarget.setSize(Math.round(w * dpr), Math.round(h * dpr));
      camera.aspect = w / h;
      // Fit the open 2-panel jewel case comfortably with generous margin
      const dist = Math.max(460, 680 / Math.max(0.95, camera.aspect * 0.85));
      camera.position.set(0, 0, dist);
      camera.updateProjectionMatrix();
      rodMat.uniforms.uResolution.value.set(w * dpr, h * dpr);
      sheetMat.uniforms.uResolution.value.set(w * dpr, h * dpr);
      rodMat.uniforms.uProj.value.copy(camera.projectionMatrix);
      sheetMat.uniforms.uProj.value.copy(camera.projectionMatrix);
    };

    const getBookletCanvasPoint = (clientX: number, clientY: number): [number, number] | null => {
      const rect = canvas.getBoundingClientRect();
      pointer.x = ((clientX - rect.left) / rect.width) * 2 - 1;
      pointer.y = -((clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(pointer, camera);
      const hits = raycaster.intersectObject(bookletMesh, false);
      if (hits.length === 0 || !hits[0].uv) return null;
      const uv = hits[0].uv;
      // Because the booklet swings open 180deg, the inside face is horizontally mirrored in UV space
      const x = (1 - uv.x) * 1024;
      const y = (1 - uv.y) * 1024;
      return [x, y];
    };

    const hitDisc = (clientX: number, clientY: number): boolean => {
      const rect = canvas.getBoundingClientRect();
      pointer.x = ((clientX - rect.left) / rect.width) * 2 - 1;
      pointer.y = -((clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(pointer, camera);
      return raycaster.intersectObject(discMesh, false).length > 0;
    };

    const onPointerDown = (e: PointerEvent) => {
      dragging = true;
      movedDist = 0;
      lastPX = e.clientX;
      lastPY = e.clientY;
    };

    const onPointerMove = (e: PointerEvent) => {
      if (dragging) {
        const dx = e.clientX - lastPX;
        const dy = e.clientY - lastPY;
        lastPX = e.clientX;
        lastPY = e.clientY;
        movedDist += Math.hypot(dx, dy);
        targetYaw = clamp(targetYaw + dx * 0.006, -0.65, 0.65);
        targetPitch = clamp(targetPitch + dy * 0.005, -0.45, 0.45);
        return;
      }

      const pt = getBookletCanvasPoint(e.clientX, e.clientY);
      let nextRow = -1;
      let nextCtl: string | null = null;
      let nextTab: BookletTab | null = null;
      if (pt) {
        const [bx, by] = pt;
        nextCtl = controlAt(bx, by);
        nextTab = tabAt(bx, by);
        if (!nextCtl && !nextTab && currentTab === "tracks" && bookletLayoutRef) {
          nextRow = bookletLayoutRef.rowAt(bx, by);
        }
      }
      if (nextRow !== hoverRow || nextCtl !== hoverControl || nextTab !== hoverTab) {
        hoverRow = nextRow;
        hoverControl = nextCtl;
        hoverTab = nextTab;
        redrawBooklet();
      }
      canvas.style.cursor =
        nextCtl || nextTab || nextRow >= 0 || hitDisc(e.clientX, e.clientY)
          ? "pointer"
          : "grab";
    };

    const onPointerUp = (e: PointerEvent) => {
      const wasClick = movedDist < 6;
      dragging = false;
      targetYaw = 0;
      targetPitch = -0.06;
      if (!wasClick) return;

      const pt = getBookletCanvasPoint(e.clientX, e.clientY);
      const d = detailRef.current;
      const store = usePlayerStore.getState();
      const live = playbackRef.current.currentTrack?.album_id === d.album.id;

      if (pt) {
        const [bx, by] = pt;
        const tab = tabAt(bx, by);
        if (tab) {
          currentTab = tab;
          redrawBooklet();
          return;
        }
        const ctl = controlAt(bx, by);
        if (ctl === "play") {
          if (live) void store.togglePlayPause();
          else if (d.tracks.length > 0) void store.playTracks(d.tracks, 0, d.album.title, false);
          return;
        }
        if (ctl === "shuffle") {
          if (live) void store.toggleShuffle();
          else if (d.tracks.length > 0) void store.playTracks(d.tracks, 0, d.album.title, true);
          return;
        }
        if (ctl === "skip" && live) {
          void store.playNext();
          return;
        }
        if (ctl === "repeat") {
          void store.cycleRepeat();
          return;
        }
        if (currentTab === "tracks" && bookletLayoutRef) {
          const row = bookletLayoutRef.rowAt(bx, by);
          if (row >= 0 && d.tracks[row]) {
            void store.playTracks(d.tracks, row, d.album.title, false);
          }
          return;
        }
      }

      if (hitDisc(e.clientX, e.clientY)) {
        if (live) void store.togglePlayPause();
        else if (d.tracks.length > 0) void store.playTracks(d.tracks, 0, d.album.title, false);
      }
    };

    const onWheel = (e: WheelEvent) => {
      if (currentTab === "tracks" && bookletLayoutRef?.scrollable) {
        e.preventDefault();
        bookletScroll = clamp(bookletScroll + e.deltaY * 0.8, 0, bookletLayoutRef.maxScroll);
        redrawBooklet();
      }
    };

    const animate = (ts: number) => {
      if (disposed) return;
      const dt = lastTs ? Math.min(0.05, (ts - lastTs) / 1000) : 0.016;
      lastTs = ts;

      openElapsed = Math.min(OPEN_DURATION, openElapsed + dt);
      const t = easeOutCubic(openElapsed / OPEN_DURATION);
      lidPivot.rotation.y = -OPEN_ANGLE * t;
      // Gently center the open 2-panel spread
      caseRoot.position.x = (HALF * 0.96) * t;
      caseRoot.position.y = (1 - t) * -28;

      dragYaw += (targetYaw - dragYaw) * Math.min(1, dt * 8);
      dragPitch += (targetPitch - dragPitch) * Math.min(1, dt * 8);
      caseRoot.rotation.y = dragYaw;
      caseRoot.rotation.x = dragPitch;

      const pb = playbackRef.current;
      const shouldSpin = pb.isPlaying && pb.currentTrack?.album_id === detailRef.current.album.id;
      const targetSpin = shouldSpin ? 1.8 : 0;
      spinSpeed += (targetSpin - spinSpeed) * Math.min(1, dt * 3.5);
      spinAngle += spinSpeed * dt;
      discMesh.rotation.z = -spinAngle;
      discMat.uniforms.uSpin.value = spinAngle;

      // Pass 1: render opaque interior (disc + booklet + backing plate) into offscreen target
      for (const m of glassMeshes) m.visible = false;
      renderer.setRenderTarget(behindTarget);
      renderer.clear();
      renderer.render(scene, camera);

      // Pass 2: render full scene with refracting polycarbonate glass over behindTarget
      renderer.setRenderTarget(null);
      for (const m of glassMeshes) m.visible = true;
      renderer.render(scene, camera);
      if (present) present();

      rafId = requestAnimationFrame(animate);
    };

    canvas.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    canvas.addEventListener("wheel", onWheel, { passive: false });

    const ro = new ResizeObserver(resize);
    ro.observe(host);
    resize();
    rafId = requestAnimationFrame(animate);

    return () => {
      disposed = true;
      cancelAnimationFrame(rafId);
      ro.disconnect();
      redrawBookletRef.current = null;
      canvas.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      canvas.removeEventListener("wheel", onWheel);
      for (const d of disposables) d.dispose();
      renderer.dispose();
    };
  }, [album.id, album.cover_hash, coverDir]);

  return (
    <div
      className="fixed inset-0 z-50 flex flex-col overflow-hidden"
      style={{
        background:
          "radial-gradient(circle at 50% 42%, rgba(34, 36, 46, 0.96) 0%, rgba(11, 12, 16, 0.98) 72%)",
      }}
    >
      {/* Top Floating Navigation Pills */}
      <div className="pointer-events-none fixed top-4 right-5 left-5 z-20 flex items-center justify-between gap-3">
        <div className="pointer-events-auto flex items-center gap-2">
          <button
            type="button"
            onClick={onClose}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-white/15 bg-black/50 px-3.5 py-1.5 text-xs font-medium text-white/90 backdrop-blur-sm transition-colors hover:bg-white/15"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Back to Shelf
          </button>
          <button
            type="button"
            onClick={() => onOpenAlbumPage(album.id)}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-white/15 bg-black/50 px-3.5 py-1.5 text-xs font-medium text-white/80 backdrop-blur-sm transition-colors hover:bg-white/15 hover:text-white"
          >
            <ExternalLink className="h-3.5 w-3.5" />
            Open Album Page
          </button>
        </div>

        {(onPrev || onNext) && (
          <div className="pointer-events-auto flex items-center gap-1 rounded-full border border-white/15 bg-black/50 p-1 backdrop-blur-sm">
            <button
              type="button"
              disabled={!onPrev}
              onClick={onPrev}
              aria-label="Previous album"
              className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-white/80 transition-colors hover:bg-white/15 hover:text-white disabled:cursor-default disabled:opacity-30"
            >
              <ChevronLeft className="h-4 w-4" />
            </button>
            <button
              type="button"
              disabled={!onNext}
              onClick={onNext}
              aria-label="Next album"
              className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-white/80 transition-colors hover:bg-white/15 hover:text-white disabled:cursor-default disabled:opacity-30"
            >
              <ChevronRight className="h-4 w-4" />
            </button>
          </div>
        )}
      </div>

      {/* 3D Canvas Stage */}
      <div ref={hostRef} className="relative h-full w-full">
        <canvas ref={canvasRef} className="block h-full w-full" aria-label="Open 3D Jewel Case" />
      </div>

      <p className="pointer-events-none fixed bottom-4 left-1/2 -translate-x-1/2 text-[11px] text-white/45">
        Click a track to play · Click the disc to play/pause · Drag to turn · Esc to put back
      </p>
    </div>
  );
}
