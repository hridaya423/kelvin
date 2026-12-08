import { FRAG, VERT } from './shader';

export type Manifest = {
  name: string;
  W: number;
  H: number;
  w: number;
  h: number;
  tw: number;
  th: number;
  tmax: number;
  [key: string]: unknown;
};

const BASE = '/slabs/';
const MAPS = ['mask.webp', 'shade.webp', 'sdf.webp', 'tim.png', 'nx.webp', 'ny.webp'] as const;
const SAMPLERS = ['uMask', 'uShade', 'uSdf', 'uTim', 'uNx', 'uNy'] as const;
const TIM = 3;
const MOVING_PX = 1.2;
const UNIFORMS = ['uScreen', 'uPulse', 'uTexSize', 'uTimSize', 'uCrop', 'uTime', 'uCool', 'uDone', 'uHold', 'uPtr', 'uClock', 'uPx', 'uPageY', 'uView', 'uRail'] as const;

async function bitmap(url: string): Promise<ImageBitmap> {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: ${res.status}`);
  return createImageBitmap(await res.blob(), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
}

const slabs = new Set<Slab>();
const uploads: (() => void)[] = [];
let pumping = false;

const later: (run: () => void) => void =
  'requestIdleCallback' in window ? (run) => requestIdleCallback(run, { timeout: 400 }) : (run) => setTimeout(run, 16);

function pump(): void {
  uploads.shift()?.();
  if (uploads.length) later(pump);
  else pumping = false;
}

function queue(job: () => void): void {
  uploads.push(job);
  if (pumping) return;
  pumping = true;
  later(pump);
}

class Gpu {
  readonly canvas = document.createElement('canvas');
  readonly gl: WebGL2RenderingContext;
  readonly loc: Record<string, WebGLUniformLocation | null> = {};
  alive = true;

  constructor() {
    const gl = this.canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance' });
    if (!gl) throw new Error('webgl2');
    this.gl = gl;
    this.canvas.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      this.alive = false;
      for (const slab of slabs) slab.drop();
    });
    this.canvas.addEventListener('webglcontextrestored', () => {
      this.setup();
      this.alive = true;
      for (const slab of slabs) if (!slab.parked) void slab.load();
    });
    this.setup();
  }

  private setup(): void {
    const gl = this.gl;
    const sh = (type: number, src: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
      return s;
    };
    const prog = gl.createProgram()!;
    gl.attachShader(prog, sh(gl.VERTEX_SHADER, VERT));
    gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FRAG));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog) ?? 'link');
    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(prog, 'aPos');
    gl.enableVertexAttribArray(a);
    gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    SAMPLERS.forEach((name, unit) => gl.uniform1i(gl.getUniformLocation(prog, name), unit));
    for (const n of UNIFORMS) this.loc[n] = gl.getUniformLocation(prog, n);
  }

  texture(unit: number, img: ImageBitmap): WebGLTexture {
    const gl = this.gl;
    const linear = unit !== TIM;
    const t = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, t);
    if (linear) {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, gl.RED, gl.UNSIGNED_BYTE, img);
      gl.generateMipmap(gl.TEXTURE_2D);
    } else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB8, gl.RGB, gl.UNSIGNED_BYTE, img);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, linear ? gl.LINEAR_MIPMAP_LINEAR : gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, linear ? gl.LINEAR : gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    img.close();
    return t;
  }

  fit(w: number, h: number): void {
    const c = this.canvas;
    if (c.width >= w && c.height >= h) return;
    c.width = Math.max(c.width, w);
    c.height = Math.max(c.height, h);
  }
}

let gpu: Gpu | null | undefined;

function shared(): Gpu {
  if (gpu === undefined) {
    try {
      gpu = new Gpu();
    } catch {
      gpu = null;
    }
  }
  if (!gpu) throw new Error('webgl2');
  return gpu;
}

export class Slab {
  time = 0;
  cool = 0;
  focus: [number, number] = [0.5, 0.5];
  view: [number, number, number] | null = null;
  readonly done = new Float32Array(16).fill(1e6);
  readonly hold = new Float32Array(16);
  readonly pulse = new Float32Array(16).fill(-10);
  readonly ptr = new Float32Array(3);
  readonly rail = new Float32Array([1e5, 1e5, 1, 0]);
  manifest!: Manifest;
  ready = false;
  visible = false;
  dirty = true;
  parked = false;
  private gpu: Gpu;
  private ctx: CanvasRenderingContext2D;
  private tex: WebGLTexture[] = [];
  private loading = 0;
  private ptrTarget = new Float32Array(3);
  private movedAt = 0;
  private flowClock = 0;
  private drawnAt = 0;
  scale = 1;

  constructor(readonly canvas: HTMLCanvasElement, readonly name: string) {
    this.gpu = shared();
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('2d');
    this.ctx = ctx;
    slabs.add(this);
  }

  async load(now = false): Promise<void> {
    const turn = ++this.loading;
    const dir = BASE + this.name + '/';
    const [man, ...maps] = await Promise.all([
      this.manifest ?? (fetch(dir + 'manifest.json').then((r) => r.json()) as Promise<Manifest>),
      ...MAPS.map((f) => bitmap(dir + f)),
    ]);
    this.manifest = man;
    const stale = () => turn !== this.loading || this.parked || !this.gpu.alive;
    await new Promise<void>((done) => {
      const made: WebGLTexture[] = [];
      maps.forEach((img, unit) =>
        (now ? (job: () => void) => job() : queue)(() => {
          if (stale()) img.close();
          else made.push(this.gpu.texture(unit, img));
          if (unit < maps.length - 1) return;
          if (stale()) for (const t of made) this.gpu.gl.deleteTexture(t);
          else {
            this.tex = made;
            this.ready = true;
            this.dirty = true;
          }
          done();
        }),
      );
    });
  }

  drop(): void {
    this.loading++;
    this.ready = false;
    if (this.gpu.alive) for (const t of this.tex) this.gpu.gl.deleteTexture(t);
    this.tex = [];
  }

  park(on: boolean): void {
    if (on === this.parked) return;
    this.parked = on;
    if (on) {
      this.drop();
      this.canvas.width = 0;
      this.canvas.height = 0;
    } else void this.load();
  }

  dispose(): void {
    this.drop();
    slabs.delete(this);
  }

  pointer(clientX: number, clientY: number, on: boolean): void {
    const r = this.canvas.getBoundingClientRect();
    if (r.width === 0) return;
    const c = this.crop(r.width, r.height);
    this.ptrTarget[0] = ((clientX - r.left) / r.width) * c[0] + c[2];
    this.ptrTarget[1] = ((clientY - r.top) / r.height) * c[1] + c[3];
    this.ptrTarget[2] = on && clientX >= r.left && clientX <= r.right && clientY >= r.top && clientY <= r.bottom ? 1 : 0;
    this.movedAt = performance.now();
  }

  private crop(cw: number, ch: number): [number, number, number, number] {
    const m = this.manifest;
    const ca = cw / ch;
    const ta = m.W / m.H;
    if (this.view) {
      let w = this.view[2] / m.W;
      let h = (w * ta) / ca;
      if (h > 1) {
        w /= h;
        h = 1;
      }
      const x0 = Math.min(1 - w, Math.max(0, this.view[0] / m.W - w / 2));
      const y0 = Math.min(1 - h, Math.max(0, this.view[1] / m.H - h / 2));
      return [w, h, x0, y0];
    }
    let sx = 1;
    let sy = 1;
    if (ca > ta) sy = ta / ca;
    else sx = ca / ta;
    return [sx, sy, (1 - sx) * this.focus[0], (1 - sy) * this.focus[1]];
  }

  toClient(x: number, y: number): [number, number] {
    const r = this.canvas.getBoundingClientRect();
    const c = this.crop(r.width, r.height);
    const m = this.manifest;
    return [r.left + ((x / m.W - c[2]) / c[0]) * r.width, r.top + ((y / m.H - c[3]) / c[1]) * r.height];
  }

  toLocalY(clientY: number): number {
    const r = this.canvas.getBoundingClientRect();
    const c = this.crop(r.width, r.height);
    return (((clientY - r.top) / r.height) * c[1] + c[3]) * this.manifest.H;
  }

  draw(clock: number, moving = false): void {
    if (!this.ready) return;
    const { gl, loc } = this.gpu;
    const cv = this.canvas;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const cw = cv.clientWidth;
    const ch = cv.clientHeight;
    if (cw === 0 || ch === 0) return;
    const k = Math.min(dpr, Math.max(2880, this.manifest.w) / cw);
    const pw = Math.round(cw * k);
    const ph = Math.round(ch * k);
    if (cv.width !== pw || cv.height !== ph) {
      cv.width = pw;
      cv.height = ph;
    }
    for (let i = 0; i < 3; i++) this.ptr[i] += (this.ptrTarget[i] - this.ptr[i]) * (i === 2 ? 0.08 : 0.25);
    const c = this.crop(cw, ch);
    const m = this.manifest;
    this.scale = moving ? Math.min(1, MOVING_PX / k) : 1;
    const sw = Math.round(pw * this.scale);
    const sh = Math.round(ph * this.scale);
    this.gpu.fit(pw, ph);
    gl.viewport(0, 0, sw, sh);
    this.tex.forEach((t, unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, t);
    });
    gl.uniform2f(loc.uTexSize, m.W * 1.6, m.H * 1.6);
    gl.uniform2f(loc.uTimSize, m.tw, m.th);
    gl.uniform4f(loc.uCrop, c[0], c[1], c[2], c[3]);
    gl.uniform1f(loc.uTime, this.time);
    gl.uniform1f(loc.uCool, this.cool);
    gl.uniform1fv(loc.uDone, this.done);
    gl.uniform1fv(loc.uHold, this.hold);
    gl.uniform1fv(loc.uPulse, this.pulse);
    gl.uniform3fv(loc.uPtr, this.ptr);
    gl.uniform4fv(loc.uRail, this.rail);
    this.flowClock += Math.min(0.05, Math.max(0, clock - this.drawnAt));
    this.drawnAt = clock;
    gl.uniform1f(loc.uClock, this.flowClock);
    gl.uniform1f(loc.uPx, k * this.scale);
    const r = cv.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    gl.uniform4f(loc.uScreen, r.width / vw, r.height / vh, r.left / vw, r.top / vh);
    gl.uniform1f(loc.uPageY, (r.top + window.scrollY) * ((m.H * 1.6 * c[1]) / ch) - c[3] * m.H * 1.6);
    gl.uniform1f(loc.uView, vh / vw);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    if (this.scale < 1) this.ctx.drawImage(this.gpu.canvas, 0.5, this.gpu.canvas.height - sh + 0.5, sw - 1, sh - 1, 0, 0, pw, ph);
    else this.ctx.drawImage(this.gpu.canvas, 0, this.gpu.canvas.height - ph, pw, ph, 0, 0, pw, ph);
    this.dirty = false;
  }

  get warm(): boolean {
    return performance.now() - this.movedAt < 1200 && (this.ptr[2] > 0.01 || this.ptrTarget[2] > 0);
  }
}
