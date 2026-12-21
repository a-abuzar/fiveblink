import { deflateSync } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const outDir = join(__dirname, '..', 'src-tauri', 'icons');
mkdirSync(outDir, { recursive: true });

// CRC32 for PNG chunks
const crcTable = new Uint32Array(256);
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) {
    c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  crcTable[n] = c >>> 0;
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, 'ascii');
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0; // filter None
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }

  const idat = deflateSync(raw, { level: 9 });
  return Buffer.concat([
    signature,
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', idat),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

function encodeIco(entries) {
  // entries: Array<{ size: number, png: Buffer }>
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // ICO
  header.writeUInt16LE(entries.length, 4);

  const dir = Buffer.alloc(16 * entries.length);
  let offset = 6 + dir.length;
  entries.forEach((e, i) => {
    const base = i * 16;
    dir[base] = e.size >= 256 ? 0 : e.size;
    dir[base + 1] = e.size >= 256 ? 0 : e.size;
    dir[base + 2] = 0;
    dir[base + 3] = 0;
    dir.writeUInt16LE(1, base + 4);
    dir.writeUInt16LE(32, base + 6);
    dir.writeUInt32LE(e.png.length, base + 8);
    dir.writeUInt32LE(offset, base + 12);
    offset += e.png.length;
  });

  return Buffer.concat([header, dir, ...entries.map((e) => e.png)]);
}

function clamp01(v) {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function smoothstep(edge0, edge1, x) {
  const t = clamp01((x - edge0) / (edge1 - edge0));
  return t * t * (3 - 2 * t);
}

function blendPixel(buf, idx, r, g, b, a) {
  if (a <= 0) return;
  const dstA = buf[idx + 3] / 255;
  const outA = a + dstA * (1 - a);
  if (outA <= 0) return;
  buf[idx] = Math.round((r * a + buf[idx] * dstA * (1 - a)) / outA);
  buf[idx + 1] = Math.round((g * a + buf[idx + 1] * dstA * (1 - a)) / outA);
  buf[idx + 2] = Math.round((b * a + buf[idx + 2] * dstA * (1 - a)) / outA);
  buf[idx + 3] = Math.round(outA * 255);
}

// Signed distance to a rounded square centered at (0,0)
function sdRoundedBox(px, py, half, radius) {
  const qx = Math.abs(px) - (half - radius);
  const qy = Math.abs(py) - (half - radius);
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - radius;
}

// Almond eye outline signed distance approximation using two circular arcs
function sdEye(nx, ny, halfWidth, halfHeight) {
  // Using quadratic curve y(x) = halfHeight * (1 - (x/halfWidth)^2)
  const ax = Math.abs(nx);
  if (ax > halfWidth * 1.15) {
    return Math.hypot(ax - halfWidth, ny);
  }
  // Evaluate closest distance to top arc
  const tMax = halfWidth;
  let minD = Infinity;
  const samples = 24;
  for (let i = 0; i <= samples; i++) {
    const sx = (i / samples) * tMax;
    const u = sx / tMax;
    const sy = halfHeight * (1 - u * u);
    const d = Math.hypot(ax - sx, Math.abs(ny) - sy);
    if (d < minD) minD = d;
  }
  const u0 = clamp01(ax / tMax);
  const insideY = halfHeight * (1 - u0 * u0);
  const inside = ax <= tMax && Math.abs(ny) <= insideY;
  return inside ? -minD : minD;
}

function renderAppIcon(size) {
  const rgba = Buffer.alloc(size * size * 4);
  const ss = size <= 48 ? 3 : 2;
  const invTotal = 1 / (ss * ss);

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let ar = 0, ag = 0, ab = 0, aa = 0;
      for (let sy = 0; sy < ss; sy++) {
        for (let sx = 0; sx < ss; sx++) {
          const nx = ((x + (sx + 0.5) / ss) / size) * 2 - 1;
          const ny = ((y + (sy + 0.5) / ss) / size) * 2 - 1;

          // Rounded obsidian tile
          const dBox = sdRoundedBox(nx, ny, 0.88, 0.28);
          if (dBox > 0.02) continue;

          const tileA = clamp01(1 - smoothstep(-0.015, 0.015, dBox));
          // Subtle radial lift toward center
          const rad = Math.hypot(nx, ny + 0.08);
          const lift = clamp01(1 - rad * 0.72);
          let r = 10 + lift * 14;
          let g = 15 + lift * 22;
          let b = 22 + lift * 32;

          // Subtle cyan rim pulse border inside tile
          const rim = Math.exp(-Math.pow((dBox + 0.045) / 0.022, 2)) * 0.45;
          r += 125 * rim;
          g += 211 * rim;
          b += 252 * rim;

          // Soft ambient iris glow behind eye
          const halo = Math.exp(-Math.pow(rad / 0.52, 2)) * 0.16;
          r += 125 * halo;
          g += 211 * halo;
          b += 252 * halo;

          // Eye outer stroke
          const dEye = sdEye(nx, ny, 0.58, 0.34);
          const stroke = clamp01(1 - smoothstep(0.032, 0.056, Math.abs(dEye)));
          r = r * (1 - stroke) + 226 * stroke;
          g = g * (1 - stroke) + 240 * stroke;
          b = b * (1 - stroke) + 250 * stroke;

          // Crisp cyan iris ring
          const dIris = Math.hypot(nx, ny) - 0.19;
          const irisFill = clamp01(1 - smoothstep(-0.018, 0.018, dIris));
          if (dEye < 0.02 && irisFill > 0) {
            r = r * (1 - irisFill) + 125 * irisFill;
            g = g * (1 - irisFill) + 211 * irisFill;
            b = b * (1 - irisFill) + 252 * irisFill;
          }

          // Deep pupil center
          const dPupil = Math.hypot(nx, ny) - 0.09;
          const pupil = clamp01(1 - smoothstep(-0.015, 0.015, dPupil));
          if (pupil > 0) {
            r = r * (1 - pupil) + 11 * pupil;
            g = g * (1 - pupil) + 16 * pupil;
            b = b * (1 - pupil) + 24 * pupil;
          }

          // Tiny specular glint
          const dGlint = Math.hypot(nx - 0.06, ny + 0.06) - 0.032;
          const glint = clamp01(1 - smoothstep(-0.012, 0.012, dGlint));
          if (glint > 0) {
            r = r * (1 - glint) + 255 * glint;
            g = g * (1 - glint) + 255 * glint;
            b = b * (1 - glint) + 255 * glint;
          }

          ar += r * tileA;
          ag += g * tileA;
          ab += b * tileA;
          aa += tileA;
        }
      }
      const idx = (y * size + x) * 4;
      const outA = aa * invTotal;
      if (outA > 0) {
        rgba[idx] = Math.round(Math.min(255, ar / aa));
        rgba[idx + 1] = Math.round(Math.min(255, ag / aa));
        rgba[idx + 2] = Math.round(Math.min(255, ab / aa));
        rgba[idx + 3] = Math.round(clamp01(outA) * 255);
      }
    }
  }
  return encodePng(size, size, rgba);
}

// High-contrast tray icon legible on both dark and light Windows 11 taskbars
function renderTrayIcon(mode) {
  const size = 32;
  const rgba = Buffer.alloc(size * size * 4);
  const ss = 4;
  const invTotal = 1 / (ss * ss);

  // mode: 'active' | 'paused' | 'auto-paused'
  const ringColor =
    mode === 'active'
      ? [230, 242, 252]
      : mode === 'auto-paused'
        ? [245, 198, 130]
        : [130, 146, 166];
  const irisColor =
    mode === 'active'
      ? [125, 211, 252]
      : mode === 'auto-paused'
        ? [245, 185, 113]
        : [100, 116, 139];
  const rimColor =
    mode === 'active'
      ? [125, 211, 252]
      : mode === 'auto-paused'
        ? [245, 185, 113]
        : [100, 116, 139];

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let ar = 0, ag = 0, ab = 0, aa = 0;
      for (let sy = 0; sy < ss; sy++) {
        for (let sx = 0; sx < ss; sx++) {
          const nx = ((x + (sx + 0.5) / ss) / size) * 2 - 1;
          const ny = ((y + (sy + 0.5) / ss) / size) * 2 - 1;

          // Rounded obsidian tile so the icon reads crisply on light & dark taskbars
          const dBox = sdRoundedBox(nx, ny, 0.92, 0.3);
          if (dBox > 0.04) continue;

          const tileA = clamp01(1 - smoothstep(-0.04, 0.04, dBox));
          let r = 13;
          let g = 19;
          let b = 28;

          const rim = clamp01(1 - smoothstep(0.02, 0.06, Math.abs(dBox + 0.05))) * (mode === 'paused' ? 0.32 : 0.65);
          r = r * (1 - rim) + rimColor[0] * rim;
          g = g * (1 - rim) + rimColor[1] * rim;
          b = b * (1 - rim) + rimColor[2] * rim;

          if (mode === 'paused') {
            // Closed eyelid downward curve
            const ax = Math.abs(nx);
            if (ax <= 0.62) {
              const u = ax / 0.62;
              const lidY = 0.16 * (1 - u * u) - 0.02;
              const dLid = Math.abs(ny - lidY);
              const lidA = clamp01(1 - smoothstep(0.055, 0.095, dLid));
              r = r * (1 - lidA) + ringColor[0] * lidA;
              g = g * (1 - lidA) + ringColor[1] * lidA;
              b = b * (1 - lidA) + ringColor[2] * lidA;
            }
          } else {
            const dEye = sdEye(nx, ny, 0.64, 0.4);
            const eyeStroke = clamp01(1 - smoothstep(0.045, 0.085, Math.abs(dEye)));
            r = r * (1 - eyeStroke) + ringColor[0] * eyeStroke;
            g = g * (1 - eyeStroke) + ringColor[1] * eyeStroke;
            b = b * (1 - eyeStroke) + ringColor[2] * eyeStroke;

            const dIris = Math.hypot(nx, ny) - 0.21;
            const irisA = clamp01(1 - smoothstep(-0.03, 0.03, dIris));
            if (irisA > 0 && dEye < 0.02) {
              r = r * (1 - irisA) + irisColor[0] * irisA;
              g = g * (1 - irisA) + irisColor[1] * irisA;
              b = b * (1 - irisA) + irisColor[2] * irisA;
            }

            if (mode === 'auto-paused') {
              const dDotBg = Math.hypot(nx - 0.56, ny - 0.54) - 0.25;
              const dotBgA = clamp01(1 - smoothstep(-0.03, 0.03, dDotBg));
              r = r * (1 - dotBgA) + 13 * dotBgA;
              g = g * (1 - dotBgA) + 19 * dotBgA;
              b = b * (1 - dotBgA) + 28 * dotBgA;

              const dDot = Math.hypot(nx - 0.56, ny - 0.54) - 0.17;
              const dotA = clamp01(1 - smoothstep(-0.03, 0.03, dDot));
              r = r * (1 - dotA) + 245 * dotA;
              g = g * (1 - dotA) + 185 * dotA;
              b = b * (1 - dotA) + 113 * dotA;
            }
          }

          ar += r * tileA;
          ag += g * tileA;
          ab += b * tileA;
          aa += tileA;
        }
      }
      const idx = (y * size + x) * 4;
      const outA = aa * invTotal;
      if (outA > 0) {
        blendPixel(rgba, idx, ar / aa, ag / aa, ab / aa, clamp01(outA));
      }
    }
  }
  return encodePng(size, size, rgba);
}

const icon16 = renderAppIcon(16);
const icon32 = renderAppIcon(32);
const icon48 = renderAppIcon(48);
const icon64 = renderAppIcon(64);
const icon128 = renderAppIcon(128);
const icon256 = renderAppIcon(256);

writeFileSync(join(outDir, '32x32.png'), icon32);
writeFileSync(join(outDir, '128x128.png'), icon128);
writeFileSync(join(outDir, '128x128@2x.png'), icon256);
writeFileSync(
  join(outDir, 'icon.ico'),
  encodeIco([
    { size: 16, png: icon16 },
    { size: 32, png: icon32 },
    { size: 48, png: icon48 },
    { size: 64, png: icon64 },
    { size: 256, png: icon256 },
  ])
);
writeFileSync(join(outDir, 'tray-active.png'), renderTrayIcon('active'));
writeFileSync(join(outDir, 'tray-paused.png'), renderTrayIcon('paused'));
writeFileSync(join(outDir, 'tray-auto-paused.png'), renderTrayIcon('auto-paused'));

console.log('Generated icons in', outDir);
