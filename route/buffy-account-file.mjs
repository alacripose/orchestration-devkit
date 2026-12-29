// Buffy's signed account-file client for the buffy-route tunnel.
//
// Run from her own folder with her private key at route/keys/buffy_route_ed25519
// and the account file at route/buffy-inbox/buffy.json:
//   node buffy-account-file.mjs --ticket T-BUFFY-0051
//   node buffy-account-file.mjs --file route/buffy-inbox/buffy.json --path private/commons/buffy.json --ticket T-BUFFY-0051
//   node buffy-account-file.mjs --self-test
//   node buffy-account-file.mjs --print-key
//
// The current way-in address is fetched from the public address file by default:
//   https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/address.json
//
// No secret and no file content is printed or logged. The key is read only from the local
// key path. Every run first sends a safe request that must return a named door refusal before
// the real account-file request is signed or sent.
import { createPrivateKey, createPublicKey, createHash, sign, randomBytes } from 'node:crypto';
import { readFileSync, existsSync, statSync } from 'node:fs';

const DEFAULT_ADDRESS_URL = 'https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/address.json';
const DEFAULT_KEY = 'route/keys/buffy_route_ed25519';
const DEFAULT_FILE = 'route/buffy-inbox/buffy.json';
const DEFAULT_PATH = 'private/commons/buffy.json';
const DEFAULT_SELF_TEST_TICKET = 'T-BUFFY-0051';
const ROUTE_PATH = '/door/account-file';
const MAX_BYTES = 1024 * 1024;

function argsMap(argv) {
  const out = { _: [] };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a.startsWith('--')) {
      const k = a.slice(2);
      const v = argv[i + 1] && !argv[i + 1].startsWith('--') ? argv[++i] : true;
      out[k] = v;
    } else {
      out._.push(a);
    }
  }
  return out;
}

function b64decode(text) {
  const clean = String(text).replace(/\s+/g, '');
  if (!/^[A-Za-z0-9+/]*={0,2}$/.test(clean) || clean.length % 4 === 1) return null;
  const padded = clean + '='.repeat((4 - (clean.length % 4)) % 4);
  return Buffer.from(padded, 'base64');
}

function readSshString(buf, at) {
  if (at.p + 4 > buf.length) return null;
  const len = buf.readUInt32BE(at.p);
  at.p += 4;
  if (at.p + len > buf.length) return null;
  const out = buf.subarray(at.p, at.p + len);
  at.p += len;
  return out;
}

function parseOpenSshPrivate(text) {
  const m = text.match(/-----BEGIN OPENSSH PRIVATE KEY-----([\s\S]+?)-----END OPENSSH PRIVATE KEY-----/);
  if (!m) return null;
  const raw = b64decode(m[1]);
  if (!raw) return null;
  const magic = Buffer.from('openssh-key-v1\0', 'ascii');
  if (!raw.subarray(0, magic.length).equals(magic)) return null;
  const at = { p: magic.length };
  const cipher = readSshString(raw, at);
  const kdf = readSshString(raw, at);
  const kdfOpts = readSshString(raw, at);
  if (!cipher || !kdf || !kdfOpts) return null;
  if (cipher.toString('ascii') !== 'none' || kdf.toString('ascii') !== 'none') {
    throw new Error('encrypted OpenSSH keys are not supported here; decrypt it to an unencrypted key file first');
  }
  if (at.p + 4 > raw.length) return null;
  const nkeys = raw.readUInt32BE(at.p);
  at.p += 4;
  if (nkeys < 1) return null;
  for (let i = 0; i < nkeys; i++) {
    const pub = readSshString(raw, at);
    if (!pub) return null;
  }
  const priv = readSshString(raw, at);
  if (!priv) return null;
  let q = 0;
  if (q + 4 > priv.length) return null;
  const c1 = priv.readUInt32BE(q); q += 4;
  const c2 = priv.readUInt32BE(q); q += 4;
  if (c1 !== c2) return null;
  const qAt = { p: q };
  const kind = readSshString(priv, qAt);
  const pubKey = readSshString(priv, qAt);
  const privKey = readSshString(priv, qAt);
  if (!kind || kind.toString('ascii') !== 'ssh-ed25519' || !pubKey || pubKey.length !== 32 || !privKey || privKey.length < 32) {
    return null;
  }
  const prefix = Buffer.from('302e020100300506032b657004220420', 'hex');
  return createPrivateKey({ key: Buffer.concat([prefix, privKey.subarray(0, 32)]), format: 'der', type: 'pkcs8' });
}

function loadPrivateKey(path) {
  if (!existsSync(path)) throw new Error('private key not found at ' + path + ' (pass --key <path>)');
  const text = readFileSync(path, 'utf8');
  if (text.includes('BEGIN OPENSSH PRIVATE KEY')) {
    const k = parseOpenSshPrivate(text);
    if (!k) throw new Error('could not read the OpenSSH Ed25519 private key at ' + path);
    return k;
  }
  return createPrivateKey(text);
}

function sshString(buf) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(buf.length, 0);
  return Buffer.concat([len, buf]);
}

function keyFacts(privateKey) {
  const pub = createPublicKey(privateKey);
  const spki = pub.export({ format: 'der', type: 'spki' });
  const raw = spki.subarray(spki.length - 32);
  const blob = Buffer.concat([sshString(Buffer.from('ssh-ed25519', 'ascii')), sshString(raw)]);
  const fingerprint = 'SHA256:' + createHash('sha256').update(blob).digest('base64').replace(/=+$/, '');
  const publicLine = 'ssh-ed25519 ' + blob.toString('base64') + ' buffy_route_ed25519';
  return { spkiB64: spki.toString('base64'), raw, blob, fingerprint, publicLine };
}

const opts = argsMap(process.argv.slice(2));
const keyPath = opts.key || process.env.BUFFY_ROUTE_KEY || DEFAULT_KEY;
let privateKey;
try {
  privateKey = loadPrivateKey(keyPath);
} catch (e) {
  console.error('buffy-account-file: ' + e.message);
  process.exit(2);
}
const facts = keyFacts(privateKey);

if (opts['print-key']) {
  console.log(facts.publicLine);
  console.log('fingerprint ' + facts.fingerprint);
  process.exit(0);
}

async function resolveBaseUrl() {
  if (opts.url) return String(opts.url).replace(/\/+$/, '');
  const baseAddress = opts.address || process.env.BUFFY_ROUTE_ADDRESS || DEFAULT_ADDRESS_URL;
  const addressUrl = baseAddress + (baseAddress.includes('?') ? '&' : '?') + 't=' + Date.now();
  const r = await fetch(addressUrl, { headers: { accept: 'application/json', 'cache-control': 'no-cache' }, signal: AbortSignal.timeout(15000) });
  const text = await r.text();
  if (!r.ok) throw new Error('address fetch failed HTTP ' + r.status + ' from ' + addressUrl);
  let parsed;
  try { parsed = JSON.parse(text); } catch { throw new Error('address fetch did not return JSON from ' + addressUrl); }
  if (!parsed.url || !/^https:\/\//.test(parsed.url)) throw new Error('address file holds no https url');
  return String(parsed.url).replace(/\/+$/, '');
}

function buildAccountBody(ticket, targetPath, bytes) {
  return JSON.stringify({
    op: 'account-file',
    ticket,
    path: targetPath,
    sha256: createHash('sha256').update(bytes).digest('hex'),
    content_base64: bytes.toString('base64'),
  });
}

async function sendSigned(base, body) {
  const canonical = 'POST\n' + ROUTE_PATH + '\n\n' + body;
  const signature = sign(null, Buffer.from(canonical, 'utf8'), privateKey).toString('base64');
  const nonce = randomBytes(16).toString('hex');
  const now = String(Math.floor(Date.now() / 1000));
  const r = await fetch(base + ROUTE_PATH, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      'x-buffy-public-key': facts.spkiB64,
      'x-buffy-time': now,
      'x-buffy-nonce': nonce,
      'x-buffy-signature': signature,
    },
    body,
    signal: AbortSignal.timeout(30000),
  });
  const text = await r.text();
  let answer = null;
  try { answer = JSON.parse(text); } catch { /* keep raw text */ }
  return { status: r.status, ok: r.ok, text, answer };
}

function refusalOf(result) {
  return result.answer && typeof result.answer.refusal === 'string' ? result.answer.refusal : '';
}

const selfTest = Boolean(opts['self-test']);
const ticket = String(opts.ticket || (selfTest ? DEFAULT_SELF_TEST_TICKET : '')).trim();
const filePath = String(opts.file || DEFAULT_FILE);
const targetPath = String(opts.path || DEFAULT_PATH).trim();

if (!ticket) {
  console.error('buffy-account-file: --ticket <ticket> is required');
  console.error('usage: node buffy-account-file.mjs --ticket <ticket> [--file route/buffy-inbox/buffy.json] [--path private/commons/buffy.json]');
  process.exit(2);
}

try {
  const base = await resolveBaseUrl();
  console.error('buffy-account-file: address ' + base);
  console.error('buffy-account-file: key fingerprint ' + facts.fingerprint);

  const safeBody = JSON.stringify({ op: 'account-file-self-test', ticket });
  const safe = await sendSigned(base, safeBody);
  const safeRefusal = refusalOf(safe);
  console.error('buffy-account-file: self-test status=' + safe.status + ' refusal=' + (safeRefusal || '(none)'));
  if (!safe.ok || !safe.answer || safe.answer.held !== false || !safeRefusal.startsWith('account-file-')) {
    if (safe.answer && safe.answer.held === true) {
      console.error('buffy-account-file: self-test unexpectedly held; aborting before any account-file request');
    } else {
      console.error('buffy-account-file: self-test did not show a door refusal; aborting before any account-file request');
      console.error(safe.text);
    }
    process.exit(1);
  }
  if (selfTest) {
    console.log(safe.text);
    process.exit(0);
  }

  if (!existsSync(filePath)) {
    console.error('buffy-account-file: account file not found at ' + filePath + ' (pass --file <path>)');
    process.exit(2);
  }
  const info = statSync(filePath);
  if (!info.isFile()) {
    console.error('buffy-account-file: account file path is not a regular file: ' + filePath);
    process.exit(2);
  }
  if (info.size > MAX_BYTES) {
    console.error('buffy-account-file: account file is ' + info.size + ' bytes; the limit is ' + MAX_BYTES);
    process.exit(2);
  }
  const bytes = readFileSync(filePath);
  const body = buildAccountBody(ticket, targetPath, bytes);
  console.error('buffy-account-file: sending path ' + targetPath + ' bytes ' + bytes.length + ' sha256 ' + createHash('sha256').update(bytes).digest('hex'));
  const result = await sendSigned(base, body);
  console.log(result.text);
  process.exit(result.ok && result.answer && result.answer.held === true ? 0 : 1);
} catch (e) {
  console.error('buffy-account-file: ' + e.message);
  process.exit(1);
}
