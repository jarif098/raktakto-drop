import fs from "node:fs";
import zlib from "node:zlib";
import path from "node:path";

const outDir = path.resolve(
  "C:/Users/jarif098/.gemini/antigravity/scratch/raktakto-drop/apps/desktop/src-tauri/icons"
);
fs.mkdirSync(outDir, { recursive: true });

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const t = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([t, data])), 0);
  return Buffer.concat([len, t, data, crcBuf]);
}

function renderIconPng(size) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  const cx = size / 2;
  const cy = size / 2;
  const radius = size * 0.44;

  for (let y = 0; y < size; y++) {
    const rowOff = y * (size * 4 + 1);
    raw[rowOff] = 0;
    for (let x = 0; x < size; x++) {
      const px = rowOff + 1 + x * 4;
      const dx = (x + 0.5 - cx) / radius;
      const dy = (y + 0.5 - cy) / radius;
      const squircle = Math.pow(Math.abs(dx), 4.2) + Math.pow(Math.abs(dy), 4.2);
      if (squircle > 1.0) {
        raw[px] = 0; raw[px + 1] = 0; raw[px + 2] = 0; raw[px + 3] = 0;
        continue;
      }

      const dist = Math.hypot(dx, dy);
      let r = 10 + Math.max(0, 1 - dist * 1.1) * 34;
      let g = 10 + Math.max(0, 1 - dist * 1.3) * 6;
      let b = 15 + Math.max(0, 1 - dist * 1.2) * 10;

      if (squircle > 0.82) {
        r += 95; g += 14; b += 28;
      }

      const nx = dx * 1.35;
      const ny = (dy - 0.08) * 1.35;
      const dropInside =
        (ny >= 0 && nx * nx + ny * ny <= 0.42 * 0.42) ||
        (ny < 0 && ny >= -0.68 && Math.abs(nx) <= 0.42 * Math.pow(1 - (-ny / 0.68), 0.72));

      if (dropInside) {
        const grad = Math.max(0, Math.min(1, (ny + 0.68) / 1.1));
        r = 244 - grad * 54;
        g = 63 - grad * 42;
        b = 94 - grad * 38;
        const gx = nx + 0.12;
        const gy = ny - 0.08;
        if (gx * gx + gy * gy < 0.018) {
          r = 255; g = 185; b = 198;
        }
      }

      raw[px] = Math.min(255, Math.round(r));
      raw[px + 1] = Math.min(255, Math.round(g));
      raw[px + 2] = Math.min(255, Math.round(b));
      raw[px + 3] = 255;
    }
  }

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;

  const idat = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", idat),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

const p32 = renderIconPng(32);
const p128 = renderIconPng(128);
const p256 = renderIconPng(256);

fs.writeFileSync(path.join(outDir, "32x32.png"), p32);
fs.writeFileSync(path.join(outDir, "128x128.png"), p128);
fs.writeFileSync(path.join(outDir, "128x128@2x.png"), p256);

const entries = [
  { size: 32, data: p32 },
  { size: 0, data: p256 },
];
const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(entries.length, 4);

let offset = 6 + entries.length * 16;
const dirBufs = [];
for (const e of entries) {
  const d = Buffer.alloc(16);
  d[0] = e.size;
  d[1] = e.size;
  d[2] = 0;
  d[3] = 0;
  d.writeUInt16LE(1, 4);
  d.writeUInt16LE(32, 6);
  d.writeUInt32LE(e.data.length, 8);
  d.writeUInt32LE(offset, 12);
  offset += e.data.length;
  dirBufs.push(d);
}
fs.writeFileSync(
  path.join(outDir, "icon.ico"),
  Buffer.concat([header, ...dirBufs, ...entries.map((e) => e.data)])
);
console.log("Generated icons successfully:", outDir);
