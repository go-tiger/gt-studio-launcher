import { useEffect, useRef, useState } from 'react';
import { SkinCanvas } from './skinDraw';

type Props = {
  image: HTMLImageElement | null;
  slim: boolean;
  cape?: HTMLImageElement | null;
  width: number;
  height: number;
};

type Part = { first: number; count: number; group: 'head' | 'body' | 'rarm' | 'larm' | 'rleg' | 'lleg' | 'cape' };

type Mat = Float32Array;

function identity(): Mat {
  const m = new Float32Array(16);
  m[0] = m[5] = m[10] = m[15] = 1;
  return m;
}

function multiply(a: Mat, b: Mat): Mat {
  const out = new Float32Array(16);
  for (let col = 0; col < 4; col += 1) {
    for (let row = 0; row < 4; row += 1) {
      let sum = 0;
      for (let k = 0; k < 4; k += 1) sum += a[k * 4 + row] * b[col * 4 + k];
      out[col * 4 + row] = sum;
    }
  }
  return out;
}

function translate(x: number, y: number, z: number): Mat {
  const m = identity();
  m[12] = x;
  m[13] = y;
  m[14] = z;
  return m;
}

function rotateX(angle: number): Mat {
  const m = identity();
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  m[5] = c;
  m[6] = s;
  m[9] = -s;
  m[10] = c;
  return m;
}

function rotateY(angle: number): Mat {
  const m = identity();
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  m[0] = c;
  m[2] = -s;
  m[8] = s;
  m[10] = c;
  return m;
}

function perspective(fov: number, aspect: number, near: number, far: number): Mat {
  const f = 1 / Math.tan(fov / 2);
  const m = new Float32Array(16);
  m[0] = f / aspect;
  m[5] = f;
  m[10] = (far + near) / (near - far);
  m[11] = -1;
  m[14] = (2 * far * near) / (near - far);
  return m;
}

type Box = {
  min: [number, number, number];
  max: [number, number, number];
  uv: [number, number];
  size: [number, number, number];
  inflate?: number;
  mirror?: boolean;
};

function buildBox(box: Box, texW: number, texH: number, out: number[]): number {
  const grow = box.inflate ?? 0;
  const [x0, y0, z0] = box.min.map((v) => v - grow);
  const [x1, y1, z1] = box.max.map((v) => v + grow);
  const [u, v] = box.uv;
  const [w, h, d] = box.size;
  const mirror = box.mirror ?? false;
  type Face = { corners: [number, number, number][]; rect: [number, number, number, number]; normal: [number, number, number] };
  const rightRect: [number, number, number, number] = [u, v + d, d, h];
  const leftRect: [number, number, number, number] = [u + d + w, v + d, d, h];
  const faces: Face[] = [
    { corners: [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]], rect: [u + d, v + d, w, h], normal: [0, 0, 1] },
    { corners: [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]], rect: [u + 2 * d + w, v + d, w, h], normal: [0, 0, -1] },
    { corners: [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]], rect: mirror ? leftRect : rightRect, normal: [-1, 0, 0] },
    { corners: [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]], rect: mirror ? rightRect : leftRect, normal: [1, 0, 0] },
    { corners: [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], rect: [u + d, v, w, d], normal: [0, 1, 0] },
    { corners: [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], rect: [u + d + w, v, w, d], normal: [0, -1, 0] },
  ];
  let verts = 0;
  for (const face of faces) {
    const [rx, ry, rw, rh] = face.rect;
    let left = rx;
    let right = rx + rw;
    if (mirror) [left, right] = [right, left];
    const uvs: [number, number][] = [
      [left / texW, ry / texH],
      [right / texW, ry / texH],
      [right / texW, (ry + rh) / texH],
      [left / texW, (ry + rh) / texH],
    ];
    for (const index of [0, 1, 2, 0, 2, 3]) {
      out.push(...face.corners[index], ...uvs[index], ...face.normal);
      verts += 1;
    }
  }
  return verts;
}

function buildModel(slim: boolean, modern: boolean, texW: number, texH: number, withCape: boolean) {
  const data: number[] = [];
  const parts: Part[] = [];
  const add = (group: Part['group'], boxes: Box[]) => {
    const first = data.length / 8;
    let count = 0;
    for (const box of boxes) count += buildBox(box, texW, texH, data);
    parts.push({ first, count, group });
  };
  const aw = slim ? 3 : 4;
  add('head', [
    { min: [-4, 24, -4], max: [4, 32, 4], uv: [0, 0], size: [8, 8, 8] },
    { min: [-4, 24, -4], max: [4, 32, 4], uv: [32, 0], size: [8, 8, 8], inflate: 0.5 },
  ]);
  add('body', [
    { min: [-4, 12, -2], max: [4, 24, 2], uv: [16, 16], size: [8, 12, 4] },
    ...(modern ? [{ min: [-4, 12, -2], max: [4, 24, 2], uv: [16, 32], size: [8, 12, 4], inflate: 0.25 } as Box] : []),
  ]);
  add('rarm', [
    { min: [-4 - aw, 12, -2], max: [-4, 24, 2], uv: [40, 16], size: [aw, 12, 4] },
    ...(modern ? [{ min: [-4 - aw, 12, -2], max: [-4, 24, 2], uv: [40, 32], size: [aw, 12, 4], inflate: 0.25 } as Box] : []),
  ]);
  add('larm', [
    modern
      ? { min: [4, 12, -2], max: [4 + aw, 24, 2], uv: [32, 48], size: [aw, 12, 4] }
      : { min: [4, 12, -2], max: [4 + aw, 24, 2], uv: [40, 16], size: [aw, 12, 4], mirror: true },
    ...(modern ? [{ min: [4, 12, -2], max: [4 + aw, 24, 2], uv: [48, 48], size: [aw, 12, 4], inflate: 0.25 } as Box] : []),
  ]);
  add('rleg', [
    { min: [-4, 0, -2], max: [0, 12, 2], uv: [0, 16], size: [4, 12, 4] },
    ...(modern ? [{ min: [-4, 0, -2], max: [0, 12, 2], uv: [0, 32], size: [4, 12, 4], inflate: 0.25 } as Box] : []),
  ]);
  add('lleg', [
    modern
      ? { min: [0, 0, -2], max: [4, 12, 2], uv: [16, 48], size: [4, 12, 4] }
      : { min: [0, 0, -2], max: [4, 12, 2], uv: [0, 16], size: [4, 12, 4], mirror: true },
    ...(modern ? [{ min: [0, 0, -2], max: [4, 12, 2], uv: [0, 48], size: [4, 12, 4], inflate: 0.25 } as Box] : []),
  ]);
  if (withCape) {
    const first = data.length / 8;
    const count = buildBox({ min: [-5, 8, 2], max: [5, 24, 3], uv: [0, 0], size: [10, 16, 1] }, 64, 32, data);
    parts.push({ first, count, group: 'cape' });
  }
  return { data: new Float32Array(data), parts, armWidth: aw };
}

const VERTEX = `
attribute vec3 aPos;
attribute vec2 aUv;
attribute vec3 aNrm;
uniform mat4 uMvp;
uniform mat4 uModel;
varying vec2 vUv;
varying float vLight;
void main() {
  vec3 n = normalize(mat3(uModel) * aNrm);
  vLight = 0.58 + 0.42 * max(dot(n, normalize(vec3(0.35, 0.75, 0.55))), 0.0);
  vUv = aUv;
  gl_Position = uMvp * vec4(aPos, 1.0);
}`;

const FRAGMENT = `
precision mediump float;
varying vec2 vUv;
varying float vLight;
uniform sampler2D uTex;
void main() {
  vec4 color = texture2D(uTex, vUv);
  if (color.a < 0.5) discard;
  gl_FragColor = vec4(color.rgb * vLight, 1.0);
}`;

function compile(gl: WebGLRenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  return gl.getShaderParameter(shader, gl.COMPILE_STATUS) ? shader : null;
}

export default function SkinViewer({ image, slim, cape = null, width, height }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const yaw = useRef(-0.5);
  const drag = useRef<{ x: number; yaw: number } | null>(null);
  const [fallback, setFallback] = useState(false);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !image) return;
    const gl = canvas.getContext('webgl', { antialias: true, alpha: true });
    if (!gl) {
      setFallback(true);
      return;
    }
    const vertex = compile(gl, gl.VERTEX_SHADER, VERTEX);
    const fragment = compile(gl, gl.FRAGMENT_SHADER, FRAGMENT);
    const program = gl.createProgram();
    if (!vertex || !fragment || !program) {
      setFallback(true);
      return;
    }
    gl.attachShader(program, vertex);
    gl.attachShader(program, fragment);
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      setFallback(true);
      return;
    }
    gl.useProgram(program);

    const model = buildModel(slim, image.height >= 64, 64, image.height >= 64 ? 64 : 32, cape !== null);
    const buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, model.data, gl.STATIC_DRAW);
    const stride = 8 * 4;
    const pos = gl.getAttribLocation(program, 'aPos');
    const uv = gl.getAttribLocation(program, 'aUv');
    const nrm = gl.getAttribLocation(program, 'aNrm');
    gl.enableVertexAttribArray(pos);
    gl.vertexAttribPointer(pos, 3, gl.FLOAT, false, stride, 0);
    gl.enableVertexAttribArray(uv);
    gl.vertexAttribPointer(uv, 2, gl.FLOAT, false, stride, 12);
    gl.enableVertexAttribArray(nrm);
    gl.vertexAttribPointer(nrm, 3, gl.FLOAT, false, stride, 20);

    const makeTexture = (source: HTMLImageElement) => {
      const made = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, made);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return made;
    };
    const texture = makeTexture(image);
    const capeTexture = cape ? makeTexture(cape) : null;

    const uMvp = gl.getUniformLocation(program, 'uMvp');
    const uModel = gl.getUniformLocation(program, 'uModel');
    gl.enable(gl.DEPTH_TEST);

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    gl.viewport(0, 0, canvas.width, canvas.height);

    const proj = perspective((28 * Math.PI) / 180, width / height, 10, 300);
    const view = multiply(translate(0, 0, -78), multiply(rotateX(0.1), translate(0, -16, 0)));
    const projView = multiply(proj, view);

    let frame = 0;
    const start = performance.now();

    const render = (now: number) => {
      const seconds = (now - start) / 1000;

      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

      const swing = Math.sin(seconds * 1.6) * 0.14;
      const breathe = Math.sin(seconds * 1.6) * 0.03;
      const angles: Record<Part['group'], number> = {
        head: 0,
        body: 0,
        rarm: swing + breathe,
        larm: -swing - breathe,
        rleg: -swing * 0.6,
        lleg: swing * 0.6,
        cape: 0.12 + (swing + breathe) * 0.5,
      };
      const pivots: Record<Part['group'], [number, number, number]> = {
        head: [0, 24, 0],
        body: [0, 18, 0],
        rarm: [-(4 + model.armWidth / 2), 22, 0],
        larm: [4 + model.armWidth / 2, 22, 0],
        rleg: [-2, 12, 0],
        lleg: [2, 12, 0],
        cape: [0, 24, -2],
      };

      const world = rotateY(yaw.current);
      for (const part of model.parts) {
        const [px, py, pz] = pivots[part.group];
        let local = multiply(translate(px, py, pz), multiply(rotateX(angles[part.group]), translate(-px, -py, -pz)));
        if (part.group === 'head') {
          local = multiply(translate(0, 24, 0), multiply(rotateY(Math.sin(seconds * 0.9) * 0.22), translate(0, -24, 0)));
        }
        if (part.group === 'cape') {
          local = multiply(local, rotateY(Math.PI));
        }
        const modelMatrix = multiply(world, local);
        gl.bindTexture(gl.TEXTURE_2D, part.group === 'cape' ? capeTexture : texture);
        gl.uniformMatrix4fv(uModel, false, modelMatrix);
        gl.uniformMatrix4fv(uMvp, false, multiply(projView, modelMatrix));
        gl.drawArrays(gl.TRIANGLES, part.first, part.count);
      }
      frame = requestAnimationFrame(render);
    };
    frame = requestAnimationFrame(render);

    return () => {
      cancelAnimationFrame(frame);
      gl.deleteTexture(texture);
      if (capeTexture) gl.deleteTexture(capeTexture);
      gl.deleteBuffer(buffer);
      gl.deleteProgram(program);
      gl.deleteShader(vertex);
      gl.deleteShader(fragment);
    };
  }, [image, slim, cape, width, height]);

  if (fallback || !image) {
    return <SkinCanvas image={image} slim={slim} className="skin-canvas big" />;
  }

  return (
    <canvas
      ref={canvasRef}
      className="skin-viewer"
      style={{ width, height }}
      aria-label="스킨 미리보기, 끌어서 돌려볼 수 있어요"
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { x: event.clientX, yaw: yaw.current };
      }}
      onPointerMove={(event) => {
        if (!drag.current) return;
        yaw.current = drag.current.yaw + (event.clientX - drag.current.x) * 0.012;
      }}
      onPointerUp={() => {
        drag.current = null;
      }}
      onPointerCancel={() => {
        drag.current = null;
      }}
    />
  );
}
