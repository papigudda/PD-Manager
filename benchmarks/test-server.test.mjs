import test from 'node:test';
import assert from 'node:assert/strict';
import { createTestServer, deterministicSha256 } from './test-server.mjs';

test('benchmark server supports Range 206, 403 expiring URL, HTML WAF guard trap, and Remote ZIP EOCD', async () => {
  const server = createTestServer({ defaultSize: 256 * 1024 });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const addr = server.address();
  const baseUrl = `http://127.0.0.1:${addr.port}`;

  try {
    // 1. Range 206 exact byte check
    const r206 = await fetch(`${baseUrl}/asset.bin`, {
      headers: { Range: 'bytes=0-1023' },
    });
    assert.equal(r206.status, 206);
    assert.equal(r206.headers.get('accept-ranges'), 'bytes');
    const part = Buffer.from(await r206.arrayBuffer());
    assert.equal(part.length, 1024);

    // 2. Full download matches deterministic SHA-256
    const full = await fetch(`${baseUrl}/asset.bin`);
    assert.equal(full.status, 200);
    const fullBuf = Buffer.from(await full.arrayBuffer());
    const crypto = await import('node:crypto');
    const actualHash = crypto.createHash('sha256').update(fullBuf).digest('hex');
    assert.equal(actualHash, deterministicSha256(256 * 1024));

    // 3. Expired token returns 403, valid token returns 200
    const expired = await fetch(`${baseUrl}/expiring/asset.bin?token=expired-token`);
    assert.equal(expired.status, 403);
    const fresh = await fetch(`${baseUrl}/expiring/asset.bin?token=fresh-1`);
    assert.equal(fresh.status, 200);

    // 4. HTML WAF trap returns text/html
    const waf = await fetch(`${baseUrl}/waf-html/payload.zip`);
    assert.equal(waf.status, 200);
    assert.match(waf.headers.get('content-type') ?? '', /text\/html/i);

    // 5. Remote ZIP has valid EOCD signature PK\x05\x06
    const zipHead = await fetch(`${baseUrl}/remote.zip`, { method: 'HEAD' });
    const zipLen = Number(zipHead.headers.get('content-length'));
    assert.ok(zipLen > 22);
    const eocdRes = await fetch(`${baseUrl}/remote.zip`, {
      headers: { Range: `bytes=${zipLen - 22}-${zipLen - 1}` },
    });
    assert.equal(eocdRes.status, 206);
    const eocd = Buffer.from(await eocdRes.arrayBuffer());
    assert.equal(eocd.readUInt32LE(0), 0x06054b50);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});
