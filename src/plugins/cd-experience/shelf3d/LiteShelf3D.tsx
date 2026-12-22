// Lightweight 3D CD bookcase shelf inspired by WhiteRafalicu/spotify-reimagined (MIT License).
// Uses ~100-triangle low-poly cases, single-pass lighting, procedural wood + fluted hinge
// textures, and demand-rendered frames (0 fps when idle) so it runs smoothly even on iGPUs.
import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { useLibraryStore } from "../../../core/libraryStore";
import { usePlayerStore } from "../../../core/playerStore";
import type { AlbumSort, AlbumSummary } from "../../../core/types";
import { CdShelfView } from "../CdShelfView";
import { getCachedCover, loadCoverImage } from "./coverLoader";
import { createRenderer } from "./gl";
import { OpenJewelCase3D } from "./OpenJewelCase3D";
import {
  createContactShadowTexture,
  createDividerTexture,
  createFlutedHingeTexture,
  createWoodTextures,
  drawAlbumSpine,
  SHELF_THEMES,
  thicknessForAlbum,
  type ShelfLookId,
} from "./shelfTextures";

type QualityPreset = "auto" | "low" | "medium" | "high";

interface LiteShelf3DProps {
  albums: AlbumSummary[];
  sortMode: AlbumSort;
  onOpenAlbum: (albumId: number) => void;
  onPlayAlbum: (albumId: number) => void;
  onAlbumContextMenu: (e: React.MouseEvent, albumId: number, title: string) => void;
}

const CASE_H = 14.6;
const CASE_D = 14.6;
const BASE_W = 1.04;
const GAP = 0.16;
const BOARD_H = 1.45;
const ROW_GAP = 4.6;
const ROW_PITCH = CASE_H + BOARD_H + ROW_GAP;
const DIVIDER_W = 0.24;
const DIVIDER_GAP = 0.55;
const MIN_ROWS = 3;
const CLEAR_Z = CASE_D + 2.0;
const SPRING_K = 170;
const SPRING_C = 20;
const BASE_CAM_DIST = 82;
const CAM_FOV = 32;

const SPINE_PX: [number, number] = [64, 512];

function getBucketLabel(album: AlbumSummary, sortMode: AlbumSort): string {
  if (sortMode === "year") {
    return album.year ? String(album.year) : "?";
  }
  const src = (sortMode === "artist" ? album.artist : album.title).trim();
  const ch = src.charAt(0).toUpperCase();
  return ch >= "A" && ch <= "Z" ? ch : "#";
}

function resolveDpr(quality: QualityPreset): { maxDpr: number; antialias: boolean } {
  if (quality === "low") return { maxDpr: 1, antialias: false };
  if (quality === "medium") return { maxDpr: 1.5, antialias: true };
  if (quality === "high") return { maxDpr: 2, antialias: true };
  // auto
  const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
  return { maxDpr: dpr, antialias: true };
}

interface CaseSlot {
  album: AlbumSummary;
  albumIndex: number;
  group: THREE.Group;
  hitMesh: THREE.Mesh;
  coverMat: THREE.MeshStandardMaterial;
  spineCanvas: HTMLCanvasElement;
  spineTex: THREE.CanvasTexture;
  coverTex: THREE.Texture | null;
  baseX: number;
  baseY: number;
  baseZ: number;
  // spring state
  x: number;
  y: number;
  z: number;
  ry: number;
  vx: number;
  vy: number;
  vz: number;
  vry: number;
  width: number;
  thick: number;
}

export default function LiteShelf3D({
  albums,
  sortMode,
  onOpenAlbum,
  onPlayAlbum,
  onAlbumContextMenu,
}: LiteShelf3DProps) {
  const coverDir = useLibraryStore((s) => s.coverDir);
  const currentTrack = usePlayerStore((s) => s.currentTrack);
  const currentAlbumId = currentTrack?.album_id ?? null;

  const [look, setLook] = useState<ShelfLookId>(() => {
    try {
      const saved = localStorage.getItem("tonedeaf.cdShelfLook");
      if (saved === "birch" || saved === "minimal" || saved === "walnut") return saved;
    } catch {
      // ignore
    }
    return "walnut";
  });
  const [quality, setQuality] = useState<QualityPreset>(() => {
    try {
      const saved = localStorage.getItem("tonedeaf.cdShelfQuality");
      if (saved === "low" || saved === "medium" || saved === "high" || saved === "auto") {
        return saved;
      }
    } catch {
      // ignore
    }
    return "auto";
  });
  const [webglUnavailable, setWebglUnavailable] = useState(false);
  const [openAlbumId, setOpenAlbumId] = useState<number | null>(null);
  const [hoveredInfo, setHoveredInfo] = useState<AlbumSummary | null>(null);

  const hostRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const jumpRef = useRef<((label: string) => void) | null>(null);
  const rebuildLayoutRef = useRef<(() => void) | null>(null);
  const updatePlayingLedRef = useRef<((nextId: number | null) => void) | null>(null);
  const playingIdRef = useRef<number | null>(currentAlbumId);
  const contextMenuRef = useRef(onAlbumContextMenu);
  contextMenuRef.current = onAlbumContextMenu;
  const albumsRef = useRef(albums);
  albumsRef.current = albums;
  const sortModeRef = useRef(sortMode);
  sortModeRef.current = sortMode;
  const coverDirRef = useRef(coverDir);
  coverDirRef.current = coverDir;

  const persistLook = (next: ShelfLookId) => {
    setLook(next);
    try {
      localStorage.setItem("tonedeaf.cdShelfLook", next);
    } catch {
      // ignore
    }
  };

  const persistQuality = (next: QualityPreset) => {
    setQuality(next);
    try {
      localStorage.setItem("tonedeaf.cdShelfQuality", next);
    } catch {
      // ignore
    }
  };

  const showDividers = sortMode === "title" || sortMode === "artist" || sortMode === "year";
  const showDividersRef = useRef(showDividers);
  showDividersRef.current = showDividers;

  const dividerLabels = useMemo(() => {
    if (!showDividers) return [];
    const out: string[] = [];
    const seen = new Set<string>();
    for (const a of albums) {
      const l = getBucketLabel(a, sortMode);
      if (!seen.has(l)) {
        seen.add(l);
        out.push(l);
      }
    }
    return out;
  }, [albums, sortMode, showDividers]);

  useEffect(() => {
    playingIdRef.current = currentAlbumId;
    updatePlayingLedRef.current?.(currentAlbumId);
  }, [currentAlbumId]);

  useEffect(() => {
    rebuildLayoutRef.current?.();
  }, [albums, sortMode, showDividers, coverDir]);

  useEffect(() => {
    const host = hostRef.current;
    const canvas = canvasRef.current;
    if (!host || !canvas) return;

    const theme = SHELF_THEMES[look];
    const { maxDpr, antialias } = resolveDpr(quality);

    const managed = createRenderer(canvas, {
      antialias,
      alpha: false,
      powerPreference: "low-power",
    });
    if (!managed) {
      setWebglUnavailable(true);
      return;
    }
    const { renderer, present } = managed;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, maxDpr));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.08;
    renderer.setClearColor(theme.wallHex, 1);

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(theme.wallHex);

    const camera = new THREE.PerspectiveCamera(CAM_FOV, 1, 1, 450);
    const disposables: { dispose: () => void }[] = [];
    const track = <T extends { dispose: () => void }>(obj: T): T => {
      disposables.push(obj);
      return obj;
    };

    // Single-pass warm art-deco bookcase lighting
    const hemi = new THREE.HemisphereLight(theme.hemiSky, theme.hemiGround, theme.hemiIntensity);
    scene.add(hemi);
    const key = new THREE.DirectionalLight(theme.keyColor, theme.keyIntensity);
    key.position.set(-22, 48, 86);
    scene.add(key);
    const fill = new THREE.DirectionalLight(theme.fillColor, theme.fillIntensity);
    fill.position.set(36, 12, 48);
    scene.add(fill);

    // Shared procedural textures & low-poly geometries
    const wood = createWoodTextures(theme);
    track(wood.map);
    track(wood.roughnessMap);
    const woodMat = track(
      new THREE.MeshStandardMaterial({
        map: wood.map,
        roughnessMap: wood.roughnessMap,
        roughness: 0.62,
        metalness: 0.05,
      }),
    );

    const backMat = track(
      new THREE.MeshStandardMaterial({
        color: theme.backHex,
        roughness: 0.92,
        metalness: 0.0,
      }),
    );

    const hingeTex = track(createFlutedHingeTexture());
    const plasticEdgeMat = track(
      new THREE.MeshStandardMaterial({
        color: 0xe6eef8,
        map: hingeTex,
        transparent: true,
        opacity: 0.72,
        roughness: 0.16,
        metalness: 0.18,
      }),
    );

    const caseBodyMat = track(
      new THREE.MeshStandardMaterial({
        color: 0x1a1c22,
        roughness: 0.25,
        metalness: 0.18,
      }),
    );

    const brassMat = track(
      new THREE.MeshStandardMaterial({
        color: 0xc9a861,
        roughness: 0.35,
        metalness: 0.82,
      }),
    );

    const ledMat = track(
      new THREE.MeshBasicMaterial({
        color: theme.ledColor,
      }),
    );

    const shadowTex = track(createContactShadowTexture());
    const shadowMat = track(
      new THREE.MeshBasicMaterial({
        map: shadowTex,
        transparent: true,
        opacity: 0.7,
        depthWrite: false,
      }),
    );

    const shelfRoot = new THREE.Group();
    scene.add(shelfRoot);

    const slots: CaseSlot[] = [];
    const hitMeshes: THREE.Mesh[] = [];
    const dividerYMap = new Map<string, number>();
    const layoutDisposables: { dispose: () => void }[] = [];
    const trackLayout = <T extends { dispose: () => void }>(obj: T): T => {
      layoutDisposables.push(obj);
      return obj;
    };
    const slotCoverImgs = new Map<number, HTMLImageElement | null>();

    let layoutGen = 0;
    let lastLayoutWidth = 0;
    let lastViewW = 0;
    let lastViewH = 0;
    let lastPlayingId: number | null = playingIdRef.current;
    let shelfWidth = 92;
    let totalHeight = 60;
    let maxScroll = 0;
    let scrollY = 0;
    let targetScrollY = 0;
    let zoom = 1;
    let targetZoom = 1;
    let hoveredSlot: CaseSlot | null = null;
    let rafId = 0;
    let lastTs = 0;
    let disposed = false;

    const unitBoxGeo = track(new THREE.BoxGeometry(1, 1, 1));
    const unitPlaneGeo = track(new THREE.PlaneGeometry(1, 1));

    const buildLayout = (viewW: number, viewH: number) => {
      const curAlbums = albumsRef.current;
      const curSort = sortModeRef.current;
      const curShowDividers = showDividersRef.current;
      const curCoverDir = coverDirRef.current;

      layoutGen += 1;
      const gen = layoutGen;
      lastViewW = viewW;
      lastViewH = viewH;

      // Clear & dispose previous shelf layout meshes (keep shared geometries/materials)
      while (shelfRoot.children.length > 0) {
        shelfRoot.remove(shelfRoot.children[0]);
      }
      for (const d of layoutDisposables) d.dispose();
      layoutDisposables.length = 0;
      slots.length = 0;
      hitMeshes.length = 0;
      dividerYMap.clear();
      slotCoverImgs.clear();
      hoveredSlot = null;
      lastPlayingId = playingIdRef.current;

      const aspect = Math.max(0.8, viewW / Math.max(1, viewH));
      const visH = 2 * BASE_CAM_DIST * Math.tan(THREE.MathUtils.degToRad(CAM_FOV / 2));
      const visW = visH * aspect;
      // Fit both left and right walnut bookcase walls cleanly inside the viewport (~5% margin)
      shelfWidth = Math.max(46, Math.min(132, visW * 0.9));
      lastLayoutWidth = shelfWidth;
      const innerW = shelfWidth - 5.2;

      type RowToken =
        | { kind: "divider"; label: string; w: number }
        | { kind: "album"; album: AlbumSummary; albumIndex: number; w: number; thick: number };

      const tokens: RowToken[] = [];
      const seenLabels = new Set<string>();
      curAlbums.forEach((album, idx) => {
        if (curShowDividers) {
          const label = getBucketLabel(album, curSort);
          if (!seenLabels.has(label)) {
            seenLabels.add(label);
            tokens.push({ kind: "divider", label, w: DIVIDER_W + DIVIDER_GAP * 2 });
          }
        }
        const thick = thicknessForAlbum(album);
        tokens.push({ kind: "album", album, albumIndex: idx, w: BASE_W * thick + GAP, thick });
      });

      const rows: RowToken[][] = [];
      let cur: RowToken[] = [];
      let used = 0;
      for (const tok of tokens) {
        if (cur.length > 0 && used + tok.w > innerW) {
          rows.push(cur);
          cur = [];
          used = 0;
        }
        cur.push(tok);
        used += tok.w;
      }
      if (cur.length > 0) rows.push(cur);
      while (rows.length < MIN_ROWS) rows.push([]);

      const roofBoardY = BOARD_H / 2 + CASE_H + ROW_GAP + BOARD_H / 2;
      const topExtentY = roofBoardY + BOARD_H / 2 + 1.0;
      const bottomExtentY = -(rows.length - 1) * ROW_PITCH - BOARD_H / 2 - 2.0;
      totalHeight = topExtentY - bottomExtentY;
      const wallCenterY = (topExtentY + bottomExtentY) / 2;

      // Bookcase back panel
      const backGeo = trackLayout(new THREE.PlaneGeometry(shelfWidth + 3.2, totalHeight + 2));
      const backMesh = new THREE.Mesh(backGeo, backMat);
      backMesh.position.set(0, wallCenterY, -CASE_D / 2 - 1.2);
      shelfRoot.add(backMesh);

      // Bookcase side cheeks
      const sideGeo = trackLayout(new RoundedBoxGeometry(2.2, totalHeight + 1.5, CASE_D + 3.5, 2, 0.35));
      for (const sx of [-shelfWidth / 2 - 0.8, shelfWidth / 2 + 0.8]) {
        const side = new THREE.Mesh(sideGeo, woodMat);
        side.position.set(sx, wallCenterY, 0.5);
        shelfRoot.add(side);
      }

      // Shelf boards + brass LED strips + cases
      const boardGeo = trackLayout(new RoundedBoxGeometry(shelfWidth + 1.2, BOARD_H, CASE_D + 3.6, 2, 0.3));
      const ledBarGeo = trackLayout(new THREE.BoxGeometry(innerW + 1, 0.24, 0.5));
      const brassCapGeo = trackLayout(new THREE.BoxGeometry(innerW + 1.6, 0.45, 0.9));

      // Top ceiling walnut board + warm brass LED bar framing Row 0
      const roofBoard = new THREE.Mesh(boardGeo, woodMat);
      roofBoard.position.set(0, roofBoardY, 0.5);
      shelfRoot.add(roofBoard);
      if (theme.brass) {
        const roofCap = new THREE.Mesh(brassCapGeo, brassMat);
        roofCap.position.set(0, roofBoardY - BOARD_H / 2 - 0.16, CASE_D * 0.38);
        shelfRoot.add(roofCap);
      }
      const roofLed = new THREE.Mesh(ledBarGeo, ledMat);
      roofLed.position.set(0, roofBoardY - BOARD_H / 2 - 0.32, CASE_D * 0.38);
      shelfRoot.add(roofLed);
      if (theme.ledIntensity > 0) {
        const roofPool = new THREE.PointLight(theme.ledColor, theme.ledIntensity * 14, 48, 1.5);
        roofPool.position.set(0, roofBoardY - 1.8, CASE_D * 0.45);
        shelfRoot.add(roofPool);
      }

      rows.forEach((row, rIdx) => {
        const boardY = -rIdx * ROW_PITCH;
        const board = new THREE.Mesh(boardGeo, woodMat);
        board.position.set(0, boardY, 0.5);
        shelfRoot.add(board);

        // Warm under-shelf LED light bar casting down onto spines below
        if (theme.brass) {
          const cap = new THREE.Mesh(brassCapGeo, brassMat);
          cap.position.set(0, boardY - BOARD_H / 2 - 0.16, CASE_D * 0.38);
          shelfRoot.add(cap);
        }
        const led = new THREE.Mesh(ledBarGeo, ledMat);
        led.position.set(0, boardY - BOARD_H / 2 - 0.32, CASE_D * 0.38);
        shelfRoot.add(led);

        // Put a subtle point light on top rows only (keeps shader/GPU light count tiny)
        if (rIdx < 3 && theme.ledIntensity > 0) {
          const pool = new THREE.PointLight(theme.ledColor, theme.ledIntensity * 12, 42, 1.5);
          pool.position.set(0, boardY - 1.6, CASE_D * 0.42);
          shelfRoot.add(pool);
        }

        const shelfTopY = boardY + BOARD_H / 2;
        let cursorX = -innerW / 2 + 1.0;

        for (const tok of row) {
          if (tok.kind === "divider") {
            const divTex = trackLayout(createDividerTexture(tok.label, theme));
            const divMat = trackLayout(
              new THREE.MeshStandardMaterial({
                map: divTex,
                roughness: 0.85,
                metalness: 0.0,
              }),
            );
            const tabMesh = new THREE.Mesh(unitBoxGeo, divMat);
            tabMesh.scale.set(DIVIDER_W, CASE_H + 1.0, CASE_D + 0.9);
            tabMesh.position.set(cursorX + tok.w / 2, shelfTopY + (CASE_H + 1.0) / 2, 0.35);
            shelfRoot.add(tabMesh);

            // Compact top tab badge rising cleanly above the case spines
            const badgeMesh = new THREE.Mesh(unitPlaneGeo, divMat);
            badgeMesh.scale.set(2.2, 1.35, 1);
            badgeMesh.position.set(cursorX + tok.w / 2, shelfTopY + CASE_H + 0.85, CASE_D / 2 + 0.55);
            shelfRoot.add(badgeMesh);

            dividerYMap.set(tok.label, boardY);
            cursorX += tok.w;
            continue;
          }

          const { album, albumIndex, thick } = tok;
          const caseW = BASE_W * thick;
          const caseX = cursorX + caseW / 2;
          const caseY = shelfTopY + CASE_H / 2;
          const caseZ = 0;

          const grp = new THREE.Group();
          grp.position.set(caseX, caseY, caseZ);

          // Main case shell (box) — tiny 12 triangles!
          const body = new THREE.Mesh(unitBoxGeo, caseBodyMat);
          body.scale.set(caseW, CASE_H, CASE_D);
          grp.add(body);

          // Clear fluted hinge strip along front spine left/right edges
          const hinge = new THREE.Mesh(unitPlaneGeo, plasticEdgeMat);
          hinge.scale.set(caseW * 0.98, CASE_H, 1);
          hinge.position.set(0, 0, CASE_D / 2 + 0.015);
          grp.add(hinge);

          // Spine canvas texture
          const spineCanvas = document.createElement("canvas");
          spineCanvas.width = SPINE_PX[0];
          spineCanvas.height = SPINE_PX[1];
          const cached = getCachedCover(curCoverDir, album.cover_hash, 300);
          slotCoverImgs.set(album.id, cached ?? null);
          drawAlbumSpine(spineCanvas, album, cached, album.id === playingIdRef.current);

          const spineTex = trackLayout(new THREE.CanvasTexture(spineCanvas));
          spineTex.colorSpace = THREE.SRGBColorSpace;
          const spineMat = trackLayout(
            new THREE.MeshStandardMaterial({
              map: spineTex,
              roughness: 0.34,
              metalness: 0.06,
            }),
          );
          const spinePlane = new THREE.Mesh(unitPlaneGeo, spineMat);
          spinePlane.scale.set(caseW * 0.9, CASE_H * 0.97, 1);
          spinePlane.position.set(0, 0, CASE_D / 2 + 0.025);
          grp.add(spinePlane);

          // Front cover art plane (faces +X so rotating ry=-Math.PI/2 brings cover forward!)
          const coverMat = trackLayout(
            new THREE.MeshStandardMaterial({
              color: 0xffffff,
              roughness: 0.22,
              metalness: 0.04,
            }),
          );
          let coverTex: THREE.Texture | null = null;
          if (cached) {
            const imgTex = trackLayout(new THREE.Texture(cached));
            imgTex.colorSpace = THREE.SRGBColorSpace;
            imgTex.needsUpdate = true;
            coverTex = imgTex;
            coverMat.map = imgTex;
          }
          // Subtle dark jewel-case bezel behind the cover art so turned cases feel crisp
          const coverBezel = new THREE.Mesh(unitPlaneGeo, caseBodyMat);
          coverBezel.scale.set(CASE_D * 0.99, CASE_H * 0.99, 1);
          coverBezel.position.set(caseW / 2 + 0.012, 0, 0);
          coverBezel.rotation.y = Math.PI / 2;
          grp.add(coverBezel);

          const coverPlane = new THREE.Mesh(unitPlaneGeo, coverMat);
          coverPlane.scale.set(CASE_D * 0.94, CASE_H * 0.94, 1);
          coverPlane.position.set(caseW / 2 + 0.025, 0, 0);
          coverPlane.rotation.y = Math.PI / 2;
          grp.add(coverPlane);

          // Contact shadow under each case
          const shadow = new THREE.Mesh(unitPlaneGeo, shadowMat);
          shadow.scale.set(caseW * 2.1, CASE_D * 1.15, 1);
          shadow.rotation.x = -Math.PI / 2;
          shadow.position.set(caseX, shelfTopY + 0.03, caseZ);
          shelfRoot.add(shadow);

          // Stationary hit proxy in shelfRoot so hovering never shifts hitbox under pointer
          const hitMesh = new THREE.Mesh(unitBoxGeo, shadowMat);
          hitMesh.visible = false;
          hitMesh.position.set(caseX, caseY, caseZ);
          hitMesh.scale.set(caseW + GAP * 0.8, CASE_H, CASE_D);
          hitMesh.userData.slotIndex = slots.length;
          shelfRoot.add(hitMesh);
          hitMeshes.push(hitMesh);

          const slot: CaseSlot = {
            album,
            albumIndex,
            group: grp,
            hitMesh,
            coverMat,
            spineCanvas,
            spineTex,
            coverTex,
            baseX: caseX,
            baseY: caseY,
            baseZ: caseZ,
            x: caseX,
            y: caseY,
            z: caseZ,
            ry: 0,
            vx: 0,
            vy: 0,
            vz: 0,
            vry: 0,
            width: caseW,
            thick,
          };
          slots.push(slot);
          shelfRoot.add(grp);

          // Async cover load (never blocks first frame)
          if (!cached && album.cover_hash) {
            void loadCoverImage(curCoverDir, album.cover_hash, 300).then((img) => {
              if (disposed || gen !== layoutGen || !img) return;
              slotCoverImgs.set(slot.album.id, img);
              drawAlbumSpine(slot.spineCanvas, slot.album, img, slot.album.id === playingIdRef.current);
              slot.spineTex.needsUpdate = true;
              const tex = new THREE.Texture(img);
              tex.colorSpace = THREE.SRGBColorSpace;
              tex.needsUpdate = true;
              layoutDisposables.push(tex);
              slot.coverTex = tex;
              slot.coverMat.map = tex;
              slot.coverMat.needsUpdate = true;
              scheduleRender();
            });
          }

          cursorX += tok.w;
        }
      });

      const firstRowCenterY = -ROW_PITCH * 0.6;
      const lastRowCenterY = -(rows.length - 1.2) * ROW_PITCH;
      maxScroll = Math.max(0, firstRowCenterY - lastRowCenterY);
      targetScrollY = Math.max(0, Math.min(maxScroll, targetScrollY));
      scrollY = targetScrollY;
    };

    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2(-99, -99);

    const updateCamera = () => {
      const baseDist = BASE_CAM_DIST / zoom;
      camera.position.set(0, 6.2 - scrollY, baseDist);
      camera.lookAt(0, 2.2 - scrollY, 0);
    };

    const resize = () => {
      const rect = host.getBoundingClientRect();
      const w = Math.max(300, Math.round(rect.width));
      const h = Math.max(260, Math.round(rect.height));
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      const aspect = Math.max(0.8, w / Math.max(1, h));
      const visH = 2 * BASE_CAM_DIST * Math.tan(THREE.MathUtils.degToRad(CAM_FOV / 2));
      const nextShelfW = Math.max(46, Math.min(132, visH * aspect * 0.9));
      if (slots.length === 0 || Math.abs(nextShelfW - lastLayoutWidth) >= 0.5) {
        buildLayout(w, h);
      }
      updateCamera();
      scheduleRender();
    };

    const stepFrame = (ts: number) => {
      rafId = 0;
      if (disposed) return;
      const dt = lastTs ? Math.min(0.05, (ts - lastTs) / 1000) : 0.016;
      lastTs = ts;

      let moving = false;

      // Smooth scroll & zoom easing
      const ds = targetScrollY - scrollY;
      if (Math.abs(ds) > 0.02) {
        scrollY += ds * Math.min(1, dt * 11);
        moving = true;
      } else {
        scrollY = targetScrollY;
      }
      const dz = targetZoom - zoom;
      if (Math.abs(dz) > 0.002) {
        zoom += dz * Math.min(1, dt * 10);
        moving = true;
      } else {
        zoom = targetZoom;
      }
      updateCamera();

      // Spring physics for hover slide-out + safe X clamping + turn to show front cover
      const innerW = shelfWidth - 5.2;
      const minSafeX = -innerW / 2 + CASE_D * 0.62;
      const maxSafeX = innerW / 2 - CASE_D * 0.62;

      for (const s of slots) {
        const isHover = s === hoveredSlot;
        const tZ = isHover ? CLEAR_Z : s.baseZ;
        const tX = isHover ? Math.max(minSafeX, Math.min(maxSafeX, s.baseX)) : s.baseX;
        const tRy = isHover && s.z > CASE_D * 0.6 ? -Math.PI / 2 + 0.22 : 0;
        const tY = isHover ? s.baseY + 0.55 : s.baseY;

        const ax = (tX - s.x) * SPRING_K - s.vx * SPRING_C;
        const az = (tZ - s.z) * SPRING_K - s.vz * SPRING_C;
        const ay = (tY - s.y) * SPRING_K - s.vy * SPRING_C;
        const ary = (tRy - s.ry) * SPRING_K - s.vry * SPRING_C;

        s.vx += ax * dt;
        s.vz += az * dt;
        s.vy += ay * dt;
        s.vry += ary * dt;
        s.x += s.vx * dt;
        s.z += s.vz * dt;
        s.y += s.vy * dt;
        s.ry += s.vry * dt;

        // Keep closed cases square so they never clip neighbours
        if (!isHover && Math.abs(s.ry) < 0.01 && Math.abs(s.vry) < 0.05) {
          s.ry = 0;
          s.vry = 0;
        }
        if (
          Math.abs(tX - s.x) > 0.01 ||
          Math.abs(s.vx) > 0.01 ||
          Math.abs(tZ - s.z) > 0.01 ||
          Math.abs(s.vz) > 0.01 ||
          Math.abs(tRy - s.ry) > 0.005 ||
          Math.abs(s.vry) > 0.01
        ) {
          moving = true;
        }

        s.group.position.set(s.x, s.y, s.z);
        s.group.rotation.y = s.ry;
      }

      renderer.render(scene, camera);
      if (present) present();

      if (moving) {
        rafId = requestAnimationFrame(stepFrame);
      } else {
        lastTs = 0;
      }
    };

    const scheduleRender = () => {
      if (!disposed && rafId === 0) {
        rafId = requestAnimationFrame(stepFrame);
      }
    };

    const pickSlot = (clientX: number, clientY: number): CaseSlot | null => {
      const rect = canvas.getBoundingClientRect();
      pointer.x = ((clientX - rect.left) / rect.width) * 2 - 1;
      pointer.y = -((clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(pointer, camera);
      const hits = raycaster.intersectObjects(hitMeshes, false);
      if (hits.length === 0) return null;
      const idx = hits[0].object.userData.slotIndex as number;
      return slots[idx] ?? null;
    };

    const onPointerMove = (e: PointerEvent) => {
      const slot = pickSlot(e.clientX, e.clientY);
      if (slot !== hoveredSlot) {
        hoveredSlot = slot;
        canvas.style.cursor = slot ? "pointer" : "default";
        setHoveredInfo(slot ? slot.album : null);
        scheduleRender();
      }
    };

    const onPointerLeave = () => {
      if (hoveredSlot) {
        hoveredSlot = null;
        canvas.style.cursor = "default";
        setHoveredInfo(null);
        scheduleRender();
      }
    };

    const onClick = (e: MouseEvent) => {
      const slot = pickSlot(e.clientX, e.clientY);
      if (slot) {
        setOpenAlbumId(slot.album.id);
      }
    };

    const onContextMenu = (e: MouseEvent) => {
      const slot = pickSlot(e.clientX, e.clientY);
      if (slot) {
        e.preventDefault();
        contextMenuRef.current(e as unknown as React.MouseEvent, slot.album.id, slot.album.title);
      }
    };

    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      if (e.ctrlKey) {
        targetZoom = Math.max(0.75, Math.min(2.1, targetZoom - e.deltaY * 0.0018));
      } else {
        targetScrollY = Math.max(0, Math.min(maxScroll, targetScrollY + e.deltaY * 0.06));
      }
      scheduleRender();
    };

    jumpRef.current = (label: string) => {
      const y = dividerYMap.get(label);
      if (y === undefined) return;
      targetScrollY = Math.max(0, Math.min(maxScroll, -y));
      scheduleRender();
    };

    rebuildLayoutRef.current = () => {
      if (disposed || lastViewW <= 0 || lastViewH <= 0) return;
      buildLayout(lastViewW, lastViewH);
      updateCamera();
      scheduleRender();
    };

    updatePlayingLedRef.current = (nextId: number | null) => {
      if (disposed || nextId === lastPlayingId) return;
      const prevId = lastPlayingId;
      lastPlayingId = nextId;
      let changed = false;
      for (const slot of slots) {
        if (slot.album.id === prevId || slot.album.id === nextId) {
          const img = slotCoverImgs.get(slot.album.id) ?? getCachedCover(coverDirRef.current, slot.album.cover_hash, 300);
          drawAlbumSpine(slot.spineCanvas, slot.album, img, slot.album.id === nextId);
          slot.spineTex.needsUpdate = true;
          changed = true;
        }
      }
      if (changed) scheduleRender();
    };

    canvas.addEventListener("pointermove", onPointerMove);
    canvas.addEventListener("pointerleave", onPointerLeave);
    canvas.addEventListener("click", onClick);
    canvas.addEventListener("contextmenu", onContextMenu);
    canvas.addEventListener("wheel", onWheel, { passive: false });

    const ro = new ResizeObserver(resize);
    ro.observe(host);
    resize();

    return () => {
      disposed = true;
      if (rafId) cancelAnimationFrame(rafId);
      ro.disconnect();
      jumpRef.current = null;
      rebuildLayoutRef.current = null;
      updatePlayingLedRef.current = null;
      canvas.removeEventListener("pointermove", onPointerMove);
      canvas.removeEventListener("pointerleave", onPointerLeave);
      canvas.removeEventListener("click", onClick);
      canvas.removeEventListener("contextmenu", onContextMenu);
      canvas.removeEventListener("wheel", onWheel);
      for (const d of layoutDisposables) d.dispose();
      for (const d of disposables) d.dispose();
      renderer.dispose();
    };
  }, [look, quality]);

  if (webglUnavailable) {
    return (
      <CdShelfView
        albums={albums}
        sortMode={sortMode}
        onOpenAlbum={onOpenAlbum}
        onPlayAlbum={onPlayAlbum}
        onAlbumContextMenu={onAlbumContextMenu}
      />
    );
  }

  const openAlbumIndex = openAlbumId !== null ? albums.findIndex((a) => a.id === openAlbumId) : -1;
  const openAlbum = openAlbumIndex >= 0 ? albums[openAlbumIndex] ?? null : null;

  return (
    <div
      ref={hostRef}
      className="relative h-full min-h-[320px] w-full flex-1 overflow-hidden rounded-xl border"
      style={{
        borderColor: "var(--border-subtle)",
        backgroundColor: SHELF_THEMES[look].bgCss,
      }}
    >
      <canvas ref={canvasRef} className="block h-full w-full" aria-label="3D CD Shelf" />

      {/* Top compact overlay toolbar */}
      <div className="pointer-events-none absolute top-3 right-3 left-3 flex flex-wrap items-center justify-between gap-2">
        <div className="pointer-events-auto flex flex-wrap items-center gap-1 rounded-full border border-white/15 bg-black/50 p-1 backdrop-blur-sm">
          {(["walnut", "birch", "minimal"] as ShelfLookId[]).map((id) => (
            <button
              key={id}
              type="button"
              onClick={() => persistLook(id)}
              className={`cursor-pointer rounded-full px-2.5 py-0.5 text-[11px] font-medium capitalize transition-colors ${
                look === id ? "bg-white/25 text-white" : "text-white/65 hover:text-white"
              }`}
            >
              {SHELF_THEMES[id].label}
            </button>
          ))}
        </div>

        <div className="pointer-events-auto flex items-center gap-1 rounded-full border border-white/15 bg-black/50 px-2 py-1 text-[11px] text-white/80 backdrop-blur-sm">
          <span className="mr-1 text-white/50">Quality</span>
          {(["auto", "low", "medium", "high"] as QualityPreset[]).map((q) => (
            <button
              key={q}
              type="button"
              onClick={() => persistQuality(q)}
              className={`cursor-pointer rounded-full px-2 py-0.5 font-medium capitalize transition-colors ${
                quality === q ? "bg-white/25 text-white" : "text-white/60 hover:text-white"
              }`}
            >
              {q}
            </button>
          ))}
        </div>
      </div>

      {/* Right-edge quick jump rail */}
      {dividerLabels.length > 1 && (
        <div className="absolute top-1/2 right-2.5 flex max-h-[70%] -translate-y-1/2 flex-col gap-0.5 overflow-y-auto rounded-full border border-white/12 bg-black/45 px-1 py-1.5 backdrop-blur-sm [&::-webkit-scrollbar]:hidden">
          {dividerLabels.map((label) => (
            <button
              key={label}
              type="button"
              onClick={() => jumpRef.current?.(label)}
              className="cursor-pointer rounded px-1 py-0.5 text-[10px] font-bold leading-none text-white/65 transition-colors hover:bg-white/20 hover:text-white"
            >
              {label}
            </button>
          ))}
        </div>
      )}

      {/* Subtle hover caption */}
      {hoveredInfo && (
        <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full border border-white/15 bg-black/65 px-4 py-1.5 text-center backdrop-blur-sm">
          <span className="text-xs font-semibold text-white">{hoveredInfo.title}</span>
          <span className="ml-2 text-xs text-white/65">
            {hoveredInfo.artist}
            {hoveredInfo.year ? ` · ${hoveredInfo.year}` : ""}
          </span>
        </div>
      )}

      {/* Open 3D Hinged Jewel Case Modal */}
      {openAlbum && (
        <OpenJewelCase3D
          album={openAlbum}
          onClose={() => setOpenAlbumId(null)}
          onOpenAlbumPage={(id) => {
            setOpenAlbumId(null);
            onOpenAlbum(id);
          }}
          onPrev={
            openAlbumIndex > 0
              ? () => setOpenAlbumId(albums[openAlbumIndex - 1].id)
              : undefined
          }
          onNext={
            openAlbumIndex >= 0 && openAlbumIndex < albums.length - 1
              ? () => setOpenAlbumId(albums[openAlbumIndex + 1].id)
              : undefined
          }
        />
      )}
    </div>
  );
}
