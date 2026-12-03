import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { CAMERA_RIG_CATALOG, evaluateSceneCamerasBaseline } from '../engine/directorSim';
import { applyCameraRigToClip } from '../engine/timelineStore';
import { CameraRigId, ProjectState } from '../engine/types';
import { Camera, Check, ChevronDown, ChevronUp, X } from 'lucide-react';

interface Soundstage3DModalProps {
  isOpen: boolean;
  initialSceneIndex?: number;
  project: ProjectState;
  onUpdateProject: (updater: (prev: ProjectState) => ProjectState) => void;
  onClose: () => void;
}

type FinishPresetId = 'titanium_ceramic' | 'obsidian_copper' | 'brushed_gold';

interface CameraPoseSpec {
  position: [number, number, number];
  target: [number, number, number];
  fov: number;
  rollRad: number;
}

const CAMERA_3D_POSES: Record<CameraRigId, CameraPoseSpec> = {
  [CameraRigId.LowAngleHero24]: {
    position: [4.1, 1.05, 4.65],
    target: [0, 0.82, 0],
    fov: 52,
    rollRad: 0,
  },
  [CameraRigId.OverTheShoulder50]: {
    position: [-4.15, 2.25, 4.65],
    target: [-0.15, 0.78, 0.15],
    fov: 38,
    rollRad: 0,
  },
  [CameraRigId.IntimateCloseUp85]: {
    position: [2.25, 1.55, 2.65],
    target: [0, 1.02, 0],
    fov: 28,
    rollRad: 0,
  },
  [CameraRigId.SlowPushIn35]: {
    position: [0.45, 1.95, 4.95],
    target: [0, 0.82, 0],
    fov: 44,
    rollRad: 0,
  },
  [CameraRigId.BirdsEye18]: {
    position: [0.2, 6.6, 1.85],
    target: [0, 0.75, 0],
    fov: 60,
    rollRad: 0,
  },
  [CameraRigId.DutchTension28]: {
    position: [-3.75, 1.45, 4.05],
    target: [0, 0.88, 0],
    fov: 46,
    rollRad: 0.14,
  },
};

// Reusable module-scope scratch objects (zero per-frame GC allocations)
const _targetPos = new THREE.Vector3();
const _targetLook = new THREE.Vector3();
const _dummyObj = new THREE.Object3D();
const _instColor = new THREE.Color();

function createContactShadowTexture(): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = 256;
  canvas.height = 256;
  const ctx = canvas.getContext('2d');
  if (ctx) {
    const grad = ctx.createRadialGradient(128, 128, 14, 128, 128, 124);
    grad.addColorStop(0, 'rgba(0, 0, 0, 0.85)');
    grad.addColorStop(0.55, 'rgba(0, 0, 0, 0.36)');
    grad.addColorStop(1, 'rgba(0, 0, 0, 0)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, 256, 256);
  }
  const tex = new THREE.CanvasTexture(canvas);
  return tex;
}

function createProceduralFloorBumpTexture(maxAnisotropy: number): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = 256;
  canvas.height = 256;
  const ctx = canvas.getContext('2d');
  if (ctx) {
    ctx.fillStyle = '#808080';
    ctx.fillRect(0, 0, 256, 256);
    // Subtle soundstage concrete tile joints & micro-grain
    ctx.strokeStyle = '#606060';
    ctx.lineWidth = 2;
    ctx.strokeRect(1, 1, 254, 254);
    ctx.strokeStyle = '#707070';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(128, 0);
    ctx.lineTo(128, 256);
    ctx.moveTo(0, 128);
    ctx.lineTo(256, 128);
    ctx.stroke();
    for (let i = 0; i < 420; i++) {
      const x = (i * 73) % 256;
      const y = (i * 137) % 256;
      const v = 116 + ((i * 29) % 26);
      ctx.fillStyle = `rgb(${v},${v},${v})`;
      ctx.fillRect(x, y, 2, 2);
    }
  }
  const tex = new THREE.CanvasTexture(canvas);
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.RepeatWrapping;
  tex.repeat.set(14, 14);
  tex.anisotropy = maxAnisotropy;
  return tex;
}

function createStageChapterRingTexture(maxAnisotropy: number): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = 512;
  canvas.height = 512;
  const ctx = canvas.getContext('2d');
  if (ctx) {
    ctx.clearRect(0, 0, 512, 512);
    const cx = 256;
    const cy = 256;

    ctx.strokeStyle = 'rgba(245, 158, 11, 0.42)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(cx, cy, 232, 0, Math.PI * 2);
    ctx.stroke();

    ctx.strokeStyle = 'rgba(148, 163, 184, 0.25)';
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(cx, cy, 168, 0, Math.PI * 2);
    ctx.stroke();

    // Degree tick marks for 180-degree continuity blocking
    for (let deg = 0; deg < 360; deg += 15) {
      const rad = (deg * Math.PI) / 180;
      const inner = deg % 45 === 0 ? 214 : 223;
      const outer = 232;
      ctx.strokeStyle =
        deg < 180 ? 'rgba(52, 211, 153, 0.55)' : 'rgba(251, 191, 36, 0.45)';
      ctx.lineWidth = deg % 45 === 0 ? 2.2 : 1.2;
      ctx.beginPath();
      ctx.moveTo(cx + Math.cos(rad) * inner, cy + Math.sin(rad) * inner);
      ctx.lineTo(cx + Math.cos(rad) * outer, cy + Math.sin(rad) * outer);
      ctx.stroke();
    }
  }
  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = maxAnisotropy;
  return tex;
}

export function Soundstage3DModal({
  isOpen,
  initialSceneIndex = 0,
  project,
  onUpdateProject,
  onClose,
}: Soundstage3DModalProps) {
  const [sceneIdx, setSceneIdx] = useState<number>(initialSceneIndex);
  const safeIdx = Math.max(0, Math.min(project.clips.length - 1, sceneIdx));
  const activeClip = project.clips[safeIdx];

  const [selectedRig, setSelectedRig] = useState<CameraRigId>(
    activeClip?.cameraRig ?? CameraRigId.LowAngleHero24
  );
  const [explodePct, setExplodePct] = useState<number>(28);
  const [finishPreset, setFinishPreset] = useState<FinishPresetId>('titanium_ceramic');
  const [dockCollapsed, setDockCollapsed] = useState<boolean>(false);
  const [appliedBanner, setAppliedBanner] = useState<string | null>(null);
  const [webglLost, setWebglLost] = useState<boolean>(false);

  const canvasMountRef = useRef<HTMLDivElement | null>(null);
  const triggerRenderRef = useRef<(() => void) | null>(null);

  // Mutable refs read inside Three.js render/transition tick without tearing down WebGL
  const targetRigRef = useRef<CameraRigId>(selectedRig);
  const cameraAnimatingRef = useRef<boolean>(true);
  const targetExplodeRef = useRef<number>(explodePct / 100);
  const finishPresetRef = useRef<FinishPresetId>(finishPreset);
  const onCloseRef = useRef<() => void>(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    setSceneIdx(initialSceneIndex);
  }, [initialSceneIndex]);

  useEffect(() => {
    if (activeClip) {
      setSelectedRig(activeClip.cameraRig);
      targetRigRef.current = activeClip.cameraRig;
      cameraAnimatingRef.current = true;
      triggerRenderRef.current?.();
    }
  }, [activeClip]);

  const handleSelectCameraPreset = (rigId: CameraRigId) => {
    setSelectedRig(rigId);
    setAppliedBanner(null);
    targetRigRef.current = rigId;
    cameraAnimatingRef.current = true;
    triggerRenderRef.current?.();
  };

  const handleChangeExplode = (nextPct: number) => {
    setExplodePct(nextPct);
    targetExplodeRef.current = nextPct / 100;
    triggerRenderRef.current?.();
  };

  const handleChangeFinish = (nextFinish: FinishPresetId) => {
    setFinishPreset(nextFinish);
    finishPresetRef.current = nextFinish;
    triggerRenderRef.current?.();
  };

  const handleCommitRigToScene = () => {
    if (!activeClip) return;
    const prevClip = safeIdx > 0 ? project.clips[safeIdx - 1] : undefined;
    const nextClip =
      safeIdx < project.clips.length - 1 ? project.clips[safeIdx + 1] : undefined;
    const evals = evaluateSceneCamerasBaseline(activeClip, prevClip, nextClip);
    const matched = evals.find((e) => e.rigId === selectedRig);

    onUpdateProject((prev) =>
      applyCameraRigToClip(
        prev,
        activeClip.id,
        selectedRig,
        matched?.overallScore ?? 92,
        matched?.rationale ?? 'Blocked interactively in 3D Soundstage.'
      )
    );
    setAppliedBanner(
      `Locked ${CAMERA_RIG_CATALOG[selectedRig].label} to ${activeClip.title} (r${
        project.videoRevision + 1
      })`
    );
  };

  // Mount Three.js WebGLRenderer & PBR Soundstage once when modal opens
  useEffect(() => {
    if (!isOpen) return;
    const container = canvasMountRef.current;
    if (!container) return;

    const isSoftwareGl = (() => {
      const probeCanvas = document.createElement('canvas');
      const gl = probeCanvas.getContext('webgl2');
      if (!gl) return true;
      const ext = gl.getExtension('WEBGL_debug_renderer_info');
      const param = ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER;
      const gpu = String(gl.getParameter(param));
      gl.getExtension('WEBGL_lose_context')?.loseContext();
      return /SwiftShader|llvmpipe|softpipe|Software|Basic Render/i.test(gpu);
    })();

    const disposables: Array<{ dispose: () => void }> = [];
    const trackDisposable = <T extends { dispose: () => void }>(item: T): T => {
      disposables.push(item);
      return item;
    };

    const width = Math.max(320, container.clientWidth || window.innerWidth);
    const height = Math.max(240, container.clientHeight || window.innerHeight);

    const renderer = new THREE.WebGLRenderer({
      antialias: !isSoftwareGl,
      powerPreference: 'high-performance',
    });
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.12;
    renderer.setPixelRatio(isSoftwareGl ? 1 : Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(width, height);
    renderer.shadowMap.enabled = !isSoftwareGl;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;

    const canvasEl = renderer.domElement;
    canvasEl.style.display = 'block';
    canvasEl.style.width = '100%';
    canvasEl.style.height = '100%';
    container.innerHTML = '';
    container.appendChild(canvasEl);

    const onContextLost = (ev: Event) => {
      ev.preventDefault();
      setWebglLost(true);
    };
    const onContextRestored = () => {
      setWebglLost(false);
    };
    canvasEl.addEventListener('webglcontextlost', onContextLost);
    canvasEl.addEventListener('webglcontextrestored', onContextRestored);

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x0d121c);
    scene.fog = new THREE.FogExp2(0x0d121c, 0.048);

    // Mandatory studio environment map (`RoomEnvironment` + `PMREMGenerator`) on every device
    const pmremGenerator = new THREE.PMREMGenerator(renderer);
    const envTarget = pmremGenerator.fromScene(new RoomEnvironment(), 0.04);
    scene.environment = envTarget.texture;
    trackDisposable(envTarget);
    pmremGenerator.dispose();

    const initialPose = CAMERA_3D_POSES[targetRigRef.current] ?? CAMERA_3D_POSES[CameraRigId.LowAngleHero24];
    const camera = new THREE.PerspectiveCamera(initialPose.fov, width / height, 0.1, 90);
    camera.position.set(...initialPose.position);
    camera.lookAt(...initialPose.target);

    const controls = new OrbitControls(camera, canvasEl);
    controls.target.set(...initialPose.target);
    controls.enableDamping = !isSoftwareGl;
    controls.dampingFactor = 0.08;
    controls.maxPolarAngle = Math.PI * 0.485;
    controls.minDistance = 1.6;
    controls.maxDistance = 14.5;

    // 3-Point Warm/Cool Studio Lighting Rig (<= 1 shadow caster)
    const hemiLight = new THREE.HemisphereLight(0x7aa2f7, 0x161b26, 0.78);
    hemiLight.position.set(0, 12, 0);
    scene.add(hemiLight);

    const keyLight = new THREE.DirectionalLight(0xffdfba, 2.35);
    keyLight.position.set(5.5, 8.2, 4.8);
    keyLight.castShadow = !isSoftwareGl;
    keyLight.shadow.mapSize.set(1024, 1024);
    keyLight.shadow.camera.near = 0.5;
    keyLight.shadow.camera.far = 25;
    const shadowBound = 7.5;
    keyLight.shadow.camera.left = -shadowBound;
    keyLight.shadow.camera.right = shadowBound;
    keyLight.shadow.camera.top = shadowBound;
    keyLight.shadow.camera.bottom = -shadowBound;
    keyLight.shadow.bias = -0.0005;
    keyLight.shadow.normalBias = 0.02;
    scene.add(keyLight);

    const rimLight = new THREE.DirectionalLight(0x67e8f9, 1.15);
    rimLight.position.set(-5.8, 4.4, -5.2);
    scene.add(rimLight);

    const maxAniso = renderer.capabilities.getMaxAnisotropy();

    // Grounded Soundstage Floor (y = 0) + Disjoint Chapter Ring (y = 0.02)
    const floorBump = trackDisposable(createProceduralFloorBumpTexture(maxAniso));
    floorBump.repeat.set(28, 28);
    const floorGeo = trackDisposable(new THREE.CircleGeometry(46, 56));
    floorGeo.rotateX(-Math.PI / 2);
    const floorMat = trackDisposable(
      new THREE.MeshStandardMaterial({
        color: 0x0f1521,
        roughness: 0.84,
        metalness: 0.12,
        bumpMap: floorBump,
        bumpScale: 0.015,
        roughnessMap: floorBump,
      })
    );
    const floorMesh = new THREE.Mesh(floorGeo, floorMat);
    floorMesh.position.y = 0;
    floorMesh.receiveShadow = true;
    scene.add(floorMesh);

    const ringTex = trackDisposable(createStageChapterRingTexture(maxAniso));
    const ringGeo = trackDisposable(new THREE.PlaneGeometry(7.6, 7.6));
    ringGeo.rotateX(-Math.PI / 2);
    const ringMat = trackDisposable(
      new THREE.MeshBasicMaterial({
        map: ringTex,
        transparent: true,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -1,
        polygonOffsetUnits: -1,
      })
    );
    const ringMesh = new THREE.Mesh(ringGeo, ringMat);
    ringMesh.position.y = 0.02;
    scene.add(ringMesh);

    const shadowTex = trackDisposable(createContactShadowTexture());
    const contactShadowGeo = trackDisposable(new THREE.CircleGeometry(1.85, 32));
    contactShadowGeo.rotateX(-Math.PI / 2);
    const contactShadowMat = trackDisposable(
      new THREE.MeshBasicMaterial({
        map: shadowTex,
        transparent: true,
        opacity: 0.44,
        depthWrite: false,
      })
    );

    // Hero Contact Shadow Disc (y = 0.015)
    const heroShadow = new THREE.Mesh(contactShadowGeo, contactShadowMat);
    heroShadow.position.set(0, 0.015, 0);
    heroShadow.scale.set(1.25, 1, 0.92);
    scene.add(heroShadow);

    // -----------------------------------------------------------------------
    // COMPOSITE HERO SUBJECT (9 Distinct Parts): Solid-State Battery Structural Pack
    // Bottom-center grounded at y = 0, varied roughness (>= 0.25 delta) & metalness
    // -----------------------------------------------------------------------
    const heroGroup = new THREE.Group();
    heroGroup.position.set(0, 0, 0);
    scene.add(heroGroup);

    // Dynamic finish materials updated when user toggles Finish Swatch
    const primaryHousingMat = trackDisposable(
      new THREE.MeshStandardMaterial({
        color: 0x1e2636,
        roughness: 0.74,
        metalness: 0.38,
      })
    );
    const brushedMetalMat = trackDisposable(
      new THREE.MeshPhysicalMaterial({
        color: 0xcbd5e1,
        roughness: 0.2,
        metalness: 0.92,
        clearcoat: 0.35,
      })
    );
    const ceramicSeparatorMat = trackDisposable(
      new THREE.MeshStandardMaterial({
        color: 0xe2e8f0,
        roughness: 0.48,
        metalness: 0.12,
      })
    );
    const anodeFoilMat = trackDisposable(
      new THREE.MeshStandardMaterial({
        color: 0xf59e0b,
        roughness: 0.16,
        metalness: 0.94,
      })
    );

    // Part 1: Beveled Grounded Stage Plinth (`ExtrudeGeometry`, y = 0..0.34)
    const plinthShape = new THREE.Shape();
    const pw = 1.28;
    const pd = 0.86;
    plinthShape.moveTo(-pw, -pd);
    plinthShape.lineTo(pw, -pd);
    plinthShape.lineTo(pw, pd);
    plinthShape.lineTo(-pw, pd);
    plinthShape.closePath();

    const plinthGeo = trackDisposable(
      new THREE.ExtrudeGeometry(plinthShape, {
        depth: 0.3,
        bevelEnabled: true,
        bevelThickness: 0.04,
        bevelSize: 0.04,
        bevelSegments: 2,
      })
    );
    plinthGeo.rotateX(-Math.PI / 2);
    plinthGeo.translate(0, 0.04, 0);
    const plinthMesh = new THREE.Mesh(plinthGeo, primaryHousingMat);
    plinthMesh.castShadow = true;
    plinthMesh.receiveShadow = true;
    heroGroup.add(plinthMesh);

    // Part 2: Lower Battery Pack Tray (`ExtrudeGeometry`, y = 0.36..0.62)
    const trayShape = new THREE.Shape();
    trayShape.moveTo(-1.08, -0.68);
    trayShape.lineTo(1.08, -0.68);
    trayShape.lineTo(1.08, 0.68);
    trayShape.lineTo(-1.08, 0.68);
    trayShape.closePath();
    const trayGeo = trackDisposable(
      new THREE.ExtrudeGeometry(trayShape, {
        depth: 0.22,
        bevelEnabled: true,
        bevelThickness: 0.03,
        bevelSize: 0.03,
        bevelSegments: 2,
      })
    );
    trayGeo.rotateX(-Math.PI / 2);
    const trayMesh = new THREE.Mesh(trayGeo, primaryHousingMat);
    trayMesh.position.y = 0.37;
    trayMesh.castShadow = true;
    trayMesh.receiveShadow = true;
    heroGroup.add(trayMesh);

    // Part 3: Twin Brushed Structural Side Rails (`BoxGeometry`, glossy metal roughness 0.20)
    const railGeo = trackDisposable(new THREE.BoxGeometry(2.26, 0.14, 0.12));
    const frontRail = new THREE.Mesh(railGeo, brushedMetalMat);
    frontRail.position.set(0, 0.54, 0.72);
    frontRail.castShadow = true;
    const backRail = new THREE.Mesh(railGeo, brushedMetalMat);
    backRail.position.set(0, 0.54, -0.72);
    backRail.castShadow = true;
    heroGroup.add(frontRail, backRail);

    // Parts 4–7: Four Explodable Solid-State LLZO Ceramic & Lithium-Metal Wafers
    const waferGeo = trackDisposable(new THREE.BoxGeometry(1.92, 0.065, 1.18));
    const waferMeshes: Array<{ mesh: THREE.Mesh; baseY: number; liftFactor: number }> = [];
    for (let i = 0; i < 4; i++) {
      const mat = i % 2 === 0 ? ceramicSeparatorMat : anodeFoilMat;
      const wMesh = new THREE.Mesh(waferGeo, mat);
      const baseY = 0.68 + i * 0.1;
      wMesh.position.y = baseY;
      wMesh.castShadow = true;
      wMesh.receiveShadow = true;
      heroGroup.add(wMesh);
      waferMeshes.push({ mesh: wMesh, baseY, liftFactor: (i + 1) * 0.22 });
    }

    // Part 8: Top Compression Platen (`ExtrudeGeometry` with bevels) + Turned HV Terminals (`LatheGeometry`)
    const topCapGroup = new THREE.Group();
    const capBaseY = 1.12;
    topCapGroup.position.y = capBaseY;
    heroGroup.add(topCapGroup);

    const capGeo = trackDisposable(
      new THREE.ExtrudeGeometry(trayShape, {
        depth: 0.1,
        bevelEnabled: true,
        bevelThickness: 0.025,
        bevelSize: 0.025,
        bevelSegments: 2,
      })
    );
    capGeo.rotateX(-Math.PI / 2);
    const capMesh = new THREE.Mesh(capGeo, brushedMetalMat);
    capMesh.castShadow = true;
    topCapGroup.add(capMesh);

    const lathePoints = [
      new THREE.Vector2(0.0, 0.0),
      new THREE.Vector2(0.14, 0.0),
      new THREE.Vector2(0.14, 0.08),
      new THREE.Vector2(0.09, 0.11),
      new THREE.Vector2(0.09, 0.24),
      new THREE.Vector2(0.12, 0.26),
      new THREE.Vector2(0.0, 0.26),
    ];
    const terminalGeo = trackDisposable(new THREE.LatheGeometry(lathePoints, 20));
    const leftTerminal = new THREE.Mesh(terminalGeo, anodeFoilMat);
    leftTerminal.position.set(-0.68, 0.12, 0);
    leftTerminal.castShadow = true;
    const rightTerminal = new THREE.Mesh(terminalGeo, anodeFoilMat);
    rightTerminal.position.set(0.68, 0.12, 0);
    rightTerminal.castShadow = true;
    topCapGroup.add(leftTerminal, rightTerminal);

    // Part 9: Cryogenic Busbar Manifold (`TubeGeometry`)
    const busbarCurve = new THREE.CatmullRomCurve3([
      new THREE.Vector3(-0.68, 0.32, 0),
      new THREE.Vector3(-0.42, 0.44, 0.28),
      new THREE.Vector3(0.42, 0.44, 0.28),
      new THREE.Vector3(0.68, 0.32, 0),
    ]);
    const busbarGeo = trackDisposable(new THREE.TubeGeometry(busbarCurve, 24, 0.032, 12, false));
    const busbarMesh = new THREE.Mesh(busbarGeo, brushedMetalMat);
    busbarMesh.castShadow = true;
    topCapGroup.add(busbarMesh);

    // -----------------------------------------------------------------------
    // SECONDARY COMPOSITE PROP (7 Parts): Cinema Dolly Track & Camera Rig
    // Grounded at y = 0 on stage-left mid-ground
    // -----------------------------------------------------------------------
    const dollyGroup = new THREE.Group();
    dollyGroup.position.set(-2.35, 0, 1.55);
    dollyGroup.rotation.y = 0.62;
    scene.add(dollyGroup);

    const dollyShadow = new THREE.Mesh(contactShadowGeo, contactShadowMat);
    dollyShadow.position.set(0, 0.015, 0);
    dollyShadow.scale.set(0.75, 1, 0.55);
    dollyGroup.add(dollyShadow);

    const darkRigMat = trackDisposable(
      new THREE.MeshStandardMaterial({ color: 0x161c28, roughness: 0.68, metalness: 0.42 })
    );
    const lensGlassMat = trackDisposable(
      new THREE.MeshStandardMaterial({ color: 0x38bdf8, roughness: 0.15, metalness: 0.85 })
    );

    // Dolly Rails (Parts 1 & 2)
    const railCurveL = new THREE.LineCurve3(
      new THREE.Vector3(-1.1, 0.035, -0.26),
      new THREE.Vector3(1.1, 0.035, -0.26)
    );
    const railCurveR = new THREE.LineCurve3(
      new THREE.Vector3(-1.1, 0.035, 0.26),
      new THREE.Vector3(1.1, 0.035, 0.26)
    );
    const trackGeoL = trackDisposable(new THREE.TubeGeometry(railCurveL, 8, 0.025, 10, false));
    const trackGeoR = trackDisposable(new THREE.TubeGeometry(railCurveR, 8, 0.025, 10, false));
    dollyGroup.add(
      new THREE.Mesh(trackGeoL, brushedMetalMat),
      new THREE.Mesh(trackGeoR, brushedMetalMat)
    );

    // Carriage Base + Column + Cinema Body + Matte Box + Prime Lens (Parts 3..7)
    const bogieGeo = trackDisposable(new THREE.BoxGeometry(0.68, 0.08, 0.62));
    const bogieMesh = new THREE.Mesh(bogieGeo, darkRigMat);
    bogieMesh.position.y = 0.1;
    const columnGeo = trackDisposable(new THREE.CylinderGeometry(0.07, 0.09, 0.88, 16));
    const columnMesh = new THREE.Mesh(columnGeo, brushedMetalMat);
    columnMesh.position.y = 0.58;
    const camBodyGeo = trackDisposable(new THREE.BoxGeometry(0.36, 0.24, 0.22));
    const camBodyMesh = new THREE.Mesh(camBodyGeo, darkRigMat);
    camBodyMesh.position.set(0.05, 1.1, 0);
    const lensBarrelGeo = trackDisposable(new THREE.CylinderGeometry(0.075, 0.085, 0.22, 18));
    lensBarrelGeo.rotateZ(Math.PI / 2);
    const lensBarrelMesh = new THREE.Mesh(lensBarrelGeo, lensGlassMat);
    lensBarrelMesh.position.set(0.32, 1.1, 0);
    const matteBoxGeo = trackDisposable(new THREE.BoxGeometry(0.08, 0.22, 0.28));
    const matteBoxMesh = new THREE.Mesh(matteBoxGeo, anodeFoilMat);
    matteBoxMesh.position.set(0.45, 1.1, 0);
    dollyGroup.add(bogieMesh, columnMesh, camBodyMesh, lensBarrelMesh, matteBoxMesh);

    // -----------------------------------------------------------------------
    // INSTANCED PERIMETER ARCHITECTURE (> 20 Items): 28 Soundstage Acoustic Baffles
    // Grounded at y = 0 with ±15% scale variation, setColorAt tint, computeBoundingSphere()
    // -----------------------------------------------------------------------
    const baffleCount = 28;
    const baffleGeo = trackDisposable(new THREE.BoxGeometry(0.62, 3.2, 0.18));
    baffleGeo.translate(0, 1.6, 0); // Pivot at bottom-center (y = 0)
    const baffleMat = trackDisposable(
      new THREE.MeshStandardMaterial({
        color: 0xffffff,
        roughness: 0.82,
        metalness: 0.18,
      })
    );
    const baffleInstanced = new THREE.InstancedMesh(baffleGeo, baffleMat, baffleCount);
    baffleInstanced.receiveShadow = true;

    for (let i = 0; i < baffleCount; i++) {
      const t = i / (baffleCount - 1);
      const angle = Math.PI * 0.82 + t * Math.PI * 1.36; // Sweeping back cyclorama arc
      const radius = 9.8 + (i % 2) * 0.35;
      const scaleH = 0.86 + ((i * 37) % 29) * 0.01; // ±15% scale variation
      const scaleW = 0.9 + ((i * 19) % 21) * 0.01;

      _dummyObj.position.set(Math.cos(angle) * radius, 0, Math.sin(angle) * radius);
      _dummyObj.rotation.set(0, -angle + Math.PI / 2, 0);
      _dummyObj.scale.set(scaleW, scaleH, 1);
      _dummyObj.updateMatrix();
      baffleInstanced.setMatrixAt(i, _dummyObj.matrix);

      // Subtle cool-slate + every 7th warm tungsten accent strip
      if (i % 7 === 0) {
        _instColor.setHex(0x3b2f1e);
      } else {
        const lum = 0.09 + ((i * 13) % 7) * 0.008;
        _instColor.setRGB(lum * 0.9, lum, lum * 1.22);
      }
      baffleInstanced.setColorAt(i, _instColor);
    }
    baffleInstanced.instanceMatrix.needsUpdate = true;
    if (baffleInstanced.instanceColor) {
      baffleInstanced.instanceColor.needsUpdate = true;
    }
    baffleInstanced.computeBoundingSphere();
    scene.add(baffleInstanced);

    if (!isSoftwareGl) {
      renderer.compile(scene, camera);
    }

    // -----------------------------------------------------------------------
    // Coalesced On-Demand Render + Software-WebGL `afterDraw()` Frame Pacer
    // -----------------------------------------------------------------------
    let currentExplode = targetExplodeRef.current;
    let currentRoll = initialPose.rollRad;
    let lastTickMs = performance.now();
    let frameId = 0;
    let timerId = 0;
    let renderBusy = false;
    let renderDirty = false;
    let unmounted = false;

    const applyFinishColors = (preset: FinishPresetId) => {
      if (preset === 'obsidian_copper') {
        primaryHousingMat.color.setHex(0x111318);
        brushedMetalMat.color.setHex(0x94a3b8);
        anodeFoilMat.color.setHex(0xea580c);
      } else if (preset === 'brushed_gold') {
        primaryHousingMat.color.setHex(0x1c2230);
        brushedMetalMat.color.setHex(0xfde68a);
        anodeFoilMat.color.setHex(0xfbbf24);
      } else {
        primaryHousingMat.color.setHex(0x1e2636);
        brushedMetalMat.color.setHex(0xcbd5e1);
        anodeFoilMat.color.setHex(0xf59e0b);
      }
    };

    function afterDraw(cb: () => void) {
      const gl = renderer.getContext() as WebGL2RenderingContext;
      if (!gl || typeof gl.fenceSync !== 'function') {
        timerId = window.setTimeout(cb, 80);
        return;
      }
      const sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      gl.flush();
      const poll = () => {
        if (unmounted) return;
        const state = sync && gl.getSyncParameter(sync, gl.SYNC_STATUS);
        if (state === gl.UNSIGNALED) {
          timerId = window.setTimeout(poll, 5);
        } else {
          if (sync) gl.deleteSync(sync);
          timerId = window.setTimeout(cb, 80);
        }
      };
      timerId = window.setTimeout(poll, 5);
    }

    function drawFrameImmediate(nowMs: number): { needsMoreFrames: boolean; controlsMoved: boolean } {
      const dt = Math.min(0.08, Math.max(0.008, (nowMs - lastTickMs) / 1000));
      lastTickMs = nowMs;

      applyFinishColors(finishPresetRef.current);

      let needsMoreFrames = false;

      // Smooth exponential damping for Exploded-View layer separation
      const desiredExplode = targetExplodeRef.current;
      if (Math.abs(currentExplode - desiredExplode) > 0.002) {
        currentExplode = isSoftwareGl
          ? desiredExplode
          : THREE.MathUtils.damp(currentExplode, desiredExplode, 9, dt);
        if (Math.abs(currentExplode - desiredExplode) > 0.002) {
          needsMoreFrames = true;
        }
      } else {
        currentExplode = desiredExplode;
      }

      for (const item of waferMeshes) {
        item.mesh.position.y = item.baseY + currentExplode * item.liftFactor * 1.15;
      }
      topCapGroup.position.y = capBaseY + currentExplode * 1.22;

      // Smooth exponential camera preset transitions (cancelled on manual OrbitControls start)
      if (cameraAnimatingRef.current) {
        const pose = CAMERA_3D_POSES[targetRigRef.current];
        _targetPos.set(...pose.position);
        _targetLook.set(...pose.target);

        if (isSoftwareGl) {
          camera.position.copy(_targetPos);
          controls.target.copy(_targetLook);
          camera.fov = pose.fov;
          currentRoll = pose.rollRad;
          camera.updateProjectionMatrix();
          cameraAnimatingRef.current = false;
        } else {
          const alpha = 1 - Math.exp(-7.5 * dt);
          camera.position.lerp(_targetPos, alpha);
          controls.target.lerp(_targetLook, alpha);
          camera.fov = THREE.MathUtils.damp(camera.fov, pose.fov, 8, dt);
          currentRoll = THREE.MathUtils.damp(currentRoll, pose.rollRad, 8, dt);
          camera.updateProjectionMatrix();

          if (
            camera.position.distanceToSquared(_targetPos) < 0.0006 &&
            controls.target.distanceToSquared(_targetLook) < 0.0006 &&
            Math.abs(camera.fov - pose.fov) < 0.08
          ) {
            camera.position.copy(_targetPos);
            controls.target.copy(_targetLook);
            camera.fov = pose.fov;
            currentRoll = pose.rollRad;
            camera.updateProjectionMatrix();
            cameraAnimatingRef.current = false;
          } else {
            needsMoreFrames = true;
          }
        }
      }

      const controlsMoved = controls.update();
      if (Math.abs(currentRoll) > 0.001) {
        camera.rotation.z += currentRoll;
      }

      renderer.render(scene, camera);
      return { needsMoreFrames, controlsMoved };
    }

    function requestRender() {
      if (unmounted) return;
      if (renderBusy) {
        renderDirty = true;
        return;
      }
      renderBusy = true;
      frameId = window.requestAnimationFrame((nowMs) => {
        if (unmounted) return;
        renderDirty = false;
        const { needsMoreFrames, controlsMoved } = drawFrameImmediate(nowMs);

        const finishFrame = () => {
          renderBusy = false;
          if (renderDirty || needsMoreFrames || (controlsMoved && !isSoftwareGl)) {
            requestRender();
          }
        };

        if (isSoftwareGl) {
          afterDraw(finishFrame);
        } else {
          finishFrame();
        }
      });
    }

    triggerRenderRef.current = requestRender;

    const onControlsStart = () => {
      cameraAnimatingRef.current = false;
    };
    const onControlsChange = () => {
      requestRender();
    };
    controls.addEventListener('start', onControlsStart);
    controls.addEventListener('change', onControlsChange);

    const onResize = () => {
      if (!container || unmounted) return;
      const w = Math.max(320, container.clientWidth || window.innerWidth);
      const h = Math.max(240, container.clientHeight || window.innerHeight);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h);
      // Immediately repaint after setSize clears the WebGL drawing buffer
      drawFrameImmediate(performance.now());
    };
    window.addEventListener('resize', onResize);

    // Keyboard navigation on window (`H` to toggle Zen HUD, WASD/Arrows to orbit, Escape to exit)
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'SELECT' ||
          target.tagName === 'TEXTAREA')
      ) {
        return;
      }
      if (e.key === 'Escape') {
        onCloseRef.current();
        return;
      }
      if (e.key.toLowerCase() === 'h') {
        setDockCollapsed((prev) => !prev);
        return;
      }
      const step = 0.22;
      if (e.key === 'ArrowLeft' || e.key.toLowerCase() === 'a') {
        cameraAnimatingRef.current = false;
        camera.position.applyAxisAngle(THREE.Object3D.DEFAULT_UP, -step);
        requestRender();
      } else if (e.key === 'ArrowRight' || e.key.toLowerCase() === 'd') {
        cameraAnimatingRef.current = false;
        camera.position.applyAxisAngle(THREE.Object3D.DEFAULT_UP, step);
        requestRender();
      } else if (e.key === 'ArrowUp' || e.key.toLowerCase() === 'w') {
        cameraAnimatingRef.current = false;
        camera.position.y = Math.min(8.5, camera.position.y + 0.3);
        requestRender();
      } else if (e.key === 'ArrowDown' || e.key.toLowerCase() === 's') {
        cameraAnimatingRef.current = false;
        camera.position.y = Math.max(0.45, camera.position.y - 0.3);
        requestRender();
      }
    };
    window.addEventListener('keydown', onKeyDown);

    // Synchronous initial frame draw so canvas is never blank on mount
    drawFrameImmediate(performance.now());

    return () => {
      unmounted = true;
      triggerRenderRef.current = null;
      window.cancelAnimationFrame(frameId);
      window.clearTimeout(timerId);
      window.removeEventListener('resize', onResize);
      window.removeEventListener('keydown', onKeyDown);
      controls.removeEventListener('start', onControlsStart);
      controls.removeEventListener('change', onControlsChange);
      controls.dispose();
      canvasEl.removeEventListener('webglcontextlost', onContextLost);
      canvasEl.removeEventListener('webglcontextrestored', onContextRestored);
      for (const item of disposables) {
        item.dispose();
      }
      renderer.dispose();
    };
  }, [isOpen]);

  if (!isOpen) return null;

  const activeRigSpec = CAMERA_RIG_CATALOG[selectedRig];

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Interactive 3D Soundstage and Camera Blocking"
      data-stage-rig={selectedRig}
      className="fixed inset-0 z-50 w-screen h-screen overflow-hidden bg-[#07090E] text-slate-100"
    >
      {/* Isolated Full-Bleed WebGL Canvas Container (Zero sibling mutation inside) */}
      <div
        ref={canvasMountRef}
        data-testid="soundstage-3d-canvas"
        className="w-full h-full"
      />

      {webglLost && (
        <div className="absolute inset-0 flex items-center justify-center bg-[#07090E]/95 p-6 text-center">
          <p className="text-sm text-amber-300">
            WebGL rendering context paused. Restoring 3D Soundstage...
          </p>
        </div>
      )}

      {/* Minimal Top-Left Scene Spec Strip + Exit Action (No backdrop-filter over WebGL) */}
      <div className="pointer-events-none absolute top-4 inset-x-5 flex items-start justify-between gap-4">
        <div className="pointer-events-auto bg-[#121721]/95 border border-[#1E2636] rounded-lg px-3.5 py-2 space-y-0.5 max-w-md">
          <div className="flex items-center gap-2 text-xs font-semibold text-slate-100">
            <span>3D Soundstage · {activeClip?.title || 'Scene 01'}</span>
          </div>
          <div className="flex flex-wrap items-center gap-1.5 text-[11px] font-mono tabular-nums text-slate-400">
            <span>{activeRigSpec.focalLengthMm}mm Lens</span>
            <span aria-hidden="true">·</span>
            <span>{activeRigSpec.label}</span>
            <span aria-hidden="true">·</span>
            <span>Drag / WASD Orbit</span>
          </div>
        </div>

        <button
          type="button"
          onClick={onClose}
          className="pointer-events-auto inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold text-slate-100 bg-[#121721]/95 border border-[#1E2636] rounded-lg hover:border-amber-400/60 transition-colors whitespace-nowrap shrink-0"
        >
          <X className="w-3.5 h-3.5" aria-hidden="true" />
          Exit 3D Stage
        </button>
      </div>

      {/* Unified Collapsible Bottom-Center Dock (Zero mid-left/mid-right flank cards, Zero backdrop-filter) */}
      <div className="pointer-events-none absolute bottom-5 left-1/2 -translate-x-1/2 w-[94vw] max-w-[940px] flex flex-col items-center">
        <button
          type="button"
          onClick={() => setDockCollapsed((prev) => !prev)}
          aria-expanded={!dockCollapsed}
          className="pointer-events-auto inline-flex items-center gap-1.5 px-3 py-1 text-[11px] font-medium text-slate-200 bg-[#121721]/95 border border-[#1E2636] rounded-t-lg hover:text-amber-300 transition-colors whitespace-nowrap"
        >
          {dockCollapsed ? (
            <>
              <ChevronUp className="w-3.5 h-3.5" aria-hidden="true" />
              Show Controls (H)
            </>
          ) : (
            <>
              <ChevronDown className="w-3.5 h-3.5" aria-hidden="true" />
              Hide Controls (H)
            </>
          )}
        </button>

        {!dockCollapsed && (
          <div className="pointer-events-auto w-full bg-[#121721]/95 border border-[#1E2636] rounded-xl p-3 shadow-2xl space-y-2.5">
            {/* Row 1: 6 ShotBench Virtual Camera Presets (Single-line concise labels) */}
            <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-1.5">
              {(Object.keys(CAMERA_RIG_CATALOG) as CameraRigId[]).map((rigId) => {
                const spec = CAMERA_RIG_CATALOG[rigId];
                const isSelected = selectedRig === rigId;
                const cleanName = spec.label
                  .replace(/^\d+mm\s*/, '')
                  .replace('Over-the-Shoulder', 'OTS')
                  .replace('Architectural Wide / Overhead', 'Overhead Wide')
                  .replace('Macro / Choker Close-Up', 'Macro Close-Up');
                return (
                  <button
                    key={rigId}
                    type="button"
                    onClick={() => handleSelectCameraPreset(rigId)}
                    className={`px-2 py-1.5 text-[11px] font-medium rounded-md border transition-colors whitespace-nowrap truncate ${
                      isSelected
                        ? 'bg-amber-400 text-slate-950 border-amber-400 font-semibold'
                        : 'bg-[#0B0E14] text-slate-300 border-[#1E2636] hover:border-slate-600'
                    }`}
                  >
                    {spec.focalLengthMm}mm · {cleanName}
                  </button>
                );
              })}
            </div>

            {/* Row 2: Scene Selector, Exploded Pack Slider, Finish Swatch & Commit Action */}
            <div className="flex flex-wrap items-center justify-between gap-3 pt-2 border-t border-[#1E2636]">
              <div className="flex flex-wrap items-center gap-3">
                <div>
                  <label htmlFor="stage3d-scene-select" className="sr-only">
                    Target Timeline Scene
                  </label>
                  <select
                    id="stage3d-scene-select"
                    value={safeIdx}
                    onChange={(e) => {
                      setSceneIdx(Number(e.target.value));
                      setAppliedBanner(null);
                    }}
                    className="px-2.5 py-1.5 text-xs text-slate-100 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                  >
                    {project.clips.map((c, idx) => (
                      <option key={c.id} value={idx}>
                        {c.title}
                      </option>
                    ))}
                  </select>
                </div>

                <div className="flex items-center gap-2">
                  <label
                    htmlFor="stage3d-explode-slider"
                    className="text-xs text-slate-300 whitespace-nowrap"
                  >
                    Exploded Cell Stack
                  </label>
                  <input
                    id="stage3d-explode-slider"
                    type="range"
                    min={0}
                    max={100}
                    value={explodePct}
                    onChange={(e) => handleChangeExplode(Number(e.target.value))}
                    className="w-28 accent-amber-400"
                  />
                  <span className="text-xs font-mono tabular-nums text-slate-300 w-9">
                    {explodePct}%
                  </span>
                </div>

                <div>
                  <label htmlFor="stage3d-finish-select" className="sr-only">
                    Pack Material Finish
                  </label>
                  <select
                    id="stage3d-finish-select"
                    value={finishPreset}
                    onChange={(e) => handleChangeFinish(e.target.value as FinishPresetId)}
                    className="px-2.5 py-1.5 text-xs text-slate-200 bg-[#0B0E14] border border-[#1E2636] rounded-md"
                  >
                    <option value="titanium_ceramic">Brushed Titanium &amp; LLZO</option>
                    <option value="obsidian_copper">Obsidian &amp; Anode Copper</option>
                    <option value="brushed_gold">Champagne Gold Collector</option>
                  </select>
                </div>
              </div>

              <div className="flex items-center gap-2.5">
                {appliedBanner && (
                  <span role="status" className="text-xs text-emerald-400 font-mono">
                    {appliedBanner}
                  </span>
                )}
                <button
                  type="button"
                  onClick={handleCommitRigToScene}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold text-emerald-300 bg-emerald-950/60 border border-emerald-700/70 rounded-lg hover:bg-emerald-900/60 transition-colors whitespace-nowrap shrink-0"
                >
                  {activeClip?.cameraRig === selectedRig ? (
                    <>
                      <Check className="w-3.5 h-3.5" aria-hidden="true" />
                      Active on Scene
                    </>
                  ) : (
                    <>
                      <Camera className="w-3.5 h-3.5" aria-hidden="true" />
                      Apply 3D Rig to Scene
                    </>
                  )}
                </button>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
