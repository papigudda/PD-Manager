import http from 'node:http';
import crypto from 'node:crypto';
import path from 'node:path';
import { URL, pathToFileURL } from 'node:url';

function crc32(buf) {
  let crc = 0xffffffff;
  for (let i = 0; i < buf.length; i += 1) {
    crc ^= buf[i];
    for (let j = 0; j < 8; j += 1) {
      crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

export function buildDeterministicZipBuffer(entries) {
  const localChunks = [];
  const centralChunks = [];
  let offset = 0;

  for (const entry of entries) {
    const nameBuf = Buffer.from(entry.name, 'utf8');
    const dataBuf = Buffer.from(entry.data);
    const crc = crc32(dataBuf);

    const localHeader = Buffer.alloc(30);
    localHeader.writeUInt32LE(0x04034b50, 0);
    localHeader.writeUInt16LE(20, 4);
    localHeader.writeUInt16LE(0, 6);
    localHeader.writeUInt16LE(0, 8); // store (uncompressed)
    localHeader.writeUInt16LE(0, 10);
    localHeader.writeUInt16LE(0, 12);
    localHeader.writeUInt32LE(crc, 14);
    localHeader.writeUInt32LE(dataBuf.length, 18);
    localHeader.writeUInt32LE(dataBuf.length, 22);
    localHeader.writeUInt16LE(nameBuf.length, 26);
    localHeader.writeUInt16LE(0, 28);

    const centralHeader = Buffer.alloc(46);
    centralHeader.writeUInt32LE(0x02014b50, 0);
    centralHeader.writeUInt16LE(20, 4);
    centralHeader.writeUInt16LE(20, 6);
    centralHeader.writeUInt16LE(0, 8);
    centralHeader.writeUInt16LE(0, 10);
    centralHeader.writeUInt16LE(0, 12);
    centralHeader.writeUInt16LE(0, 14);
    centralHeader.writeUInt32LE(crc, 16);
    centralHeader.writeUInt32LE(dataBuf.length, 20);
    centralHeader.writeUInt32LE(dataBuf.length, 24);
    centralHeader.writeUInt16LE(nameBuf.length, 28);
    centralHeader.writeUInt16LE(0, 30);
    centralHeader.writeUInt16LE(0, 32);
    centralHeader.writeUInt16LE(0, 34);
    centralHeader.writeUInt16LE(0, 36);
    centralHeader.writeUInt32LE(0, 38);
    centralHeader.writeUInt32LE(offset, 42);

    localChunks.push(localHeader, nameBuf, dataBuf);
    centralChunks.push(centralHeader, nameBuf);
    offset += localHeader.length + nameBuf.length + dataBuf.length;
  }

  const centralDir = Buffer.concat(centralChunks);
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(0, 4);
  eocd.writeUInt16LE(0, 6);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(centralDir.length, 12);
  eocd.writeUInt32LE(offset, 16);
  eocd.writeUInt16LE(0, 20);

  return Buffer.concat([...localChunks, centralDir, eocd]);
}

function deterministicPatternSlice(start, length) {
  const buf = Buffer.allocUnsafe(length);
  for (let i = 0; i < length; i += 1) {
    const pos = start + i;
    buf[i] = ((pos * 31 + (pos >>> 8) * 17) & 0xff);
  }
  return buf;
}

export function deterministicSha256(totalBytes) {
  const hash = crypto.createHash('sha256');
  const chunkSize = 1024 * 1024;
  let offset = 0;
  while (offset < totalBytes) {
    const len = Math.min(chunkSize, totalBytes - offset);
    hash.update(deterministicPatternSlice(offset, len));
    offset += len;
  }
  return hash.digest('hex');
}

export function createTestServer(options = {}) {
  const defaultSize = options.defaultSize ?? 8 * 1024 * 1024;
  const zipPayload = buildDeterministicZipBuffer([
    { name: 'README.md', data: 'PD Manager Remote ZIP Test Fixture\n' },
    { name: 'data/config.json', data: '{"engine":"pd-core","http3":true}\n' },
    { name: 'models/weights.bin', data: 'BINARY_WEIGHTS_PREVIEW_0123456789ABCDEF'.repeat(64) },
  ]);
  const expiredTokens = new Set(['expired-token']);
  const rateCounters = new Map();

  const server = http.createServer(async (req, res) => {
    const reqUrl = new URL(req.url ?? '/', 'http://127.0.0.1');
    const path = reqUrl.pathname;

    if (path === '/health') {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ ok: true }));
      return;
    }

    if (path === '/waf-html/payload.zip') {
      res.writeHead(200, {
        'Content-Type': 'text/html; charset=utf-8',
        'Content-Length': '129',
      });
      if (req.method !== 'HEAD') {
        res.end('<!doctype html><html><title>Just a moment...</title><body>Checking your browser / Cloudflare WAF</body></html>');
      } else {
        res.end();
      }
      return;
    }

    if (path === '/expiring/asset.bin') {
      const token = reqUrl.searchParams.get('token') ?? 'expired-token';
      if (expiredTokens.has(token)) {
        res.writeHead(403, { 'Content-Type': 'text/plain' });
        res.end('403 Forbidden: Signed token expired');
        return;
      }
    }

    if (path === '/rate-limit/asset.bin') {
      const count = (rateCounters.get(path) ?? 0) + 1;
      rateCounters.set(path, count);
      if (count === 2) {
        res.writeHead(429, { 'Retry-After': '1', 'Content-Type': 'text/plain' });
        res.end('Too Many Requests');
        return;
      }
    }

    const isZip = path === '/remote.zip';
    const noRange = path.startsWith('/no-range');
    const sizeParam = Number(reqUrl.searchParams.get('size'));
    const totalSize = isZip
      ? zipPayload.length
      : Number.isFinite(sizeParam) && sizeParam > 0
        ? sizeParam
        : defaultSize;

    const throttleKbps = Number(reqUrl.searchParams.get('kbps')) || 0;
    const etag = isZip ? '"pd-zip-fixture-v1"' : `"pd-bench-${totalSize}"`;
    const commonHeaders = {
      'Content-Type': isZip ? 'application/zip' : 'application/octet-stream',
      ETag: etag,
      'Last-Modified': 'Wed, 16 Dec 2026 12:00:00 GMT',
      ...(noRange ? {} : { 'Accept-Ranges': 'bytes' }),
    };

    if (req.method === 'HEAD') {
      res.writeHead(200, { ...commonHeaders, 'Content-Length': String(totalSize) });
      res.end();
      return;
    }

    let start = 0;
    let end = totalSize - 1;
    let statusCode = 200;

    if (!noRange && req.headers.range) {
      const m = /^bytes=(\d+)-(\d*)$/i.exec(req.headers.range);
      if (!m) {
        res.writeHead(416, { 'Content-Range': `bytes */${totalSize}` });
        res.end();
        return;
      }
      start = Number(m[1]);
      end = m[2] ? Math.min(totalSize - 1, Number(m[2])) : totalSize - 1;
      if (start > end || start >= totalSize) {
        res.writeHead(416, { 'Content-Range': `bytes */${totalSize}` });
        res.end();
        return;
      }
      statusCode = 206;
    }

    const len = end - start + 1;
    res.writeHead(statusCode, {
      ...commonHeaders,
      'Content-Length': String(len),
      ...(statusCode === 206 ? { 'Content-Range': `bytes ${start}-${end}/${totalSize}` } : {}),
    });

    const chunkSize = throttleKbps > 0 ? Math.max(4096, Math.round((throttleKbps * 1024) / 20)) : 262144;
    let cursor = start;
    while (cursor <= end) {
      const sliceLen = Math.min(chunkSize, end - cursor + 1);
      const buf = isZip
        ? zipPayload.subarray(cursor, cursor + sliceLen)
        : deterministicPatternSlice(cursor, sliceLen);
      if (!res.write(buf)) {
        await new Promise((resolve) => res.once('drain', resolve));
      }
      cursor += sliceLen;
      if (throttleKbps > 0 && cursor <= end) {
        const delayMs = Math.max(5, Math.round((sliceLen / 1024 / throttleKbps) * 1000));
        await new Promise((resolve) => setTimeout(resolve, delayMs));
      }
    }
    res.end();
  });

  return server;
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href.toLowerCase() === import.meta.url.toLowerCase()) {
  const port = Number(process.env.PORT ?? 9780);
  const server = createTestServer();
  server.listen(port, '127.0.0.1', () => {
    console.log(`PD Manager Benchmark Test Server listening on http://127.0.0.1:${port}`);
  });
}
