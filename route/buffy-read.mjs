// Buffy's signed client for the buffy-route door route.
//
// Run from Buffy's cloud folder with her private key at route/keys/buffy_route_ed25519:
//   node buffy-read.mjs tickets/T-BUFFY-0035.md
//   node buffy-read.mjs --op list --path tickets
//   node buffy-read.mjs --op search --path tickets --query "route"
//   node buffy-read.mjs --op write --ticket T-BUFFY-0006 --path lives/buffy/tree/probes/T-BUFFY-0006/note.txt --file note.txt
//   node buffy-read.mjs --print-key
//
// The current way-in address is fetched from the public address file by default:
//   https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/address.json
//
// No secret is printed or logged. The key is read only from the local key path.
import { createPrivateKey, createPublicKey, createHash, sign, randomBytes } from 'node:crypto';
import { readFileSync, existsSync } from 'node:fs';

const DEFAULT_ADDRESS_URL = 'https://raw.githubusercontent.com/alacripose/orchestration-devkit/main/route/address.json';
const DEFAULT_KEY = 'route/keys/buffy_route_ed25519';
const TICKET = 'T-BUFFY-0035';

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
  console.error('buffy-read: ' + e.message);
  process.exit(2);
}
const facts = keyFacts(privateKey);

if (opts['print-key']) {
  console.log(facts.publicLine);
  console.log('fingerprint ' + facts.fingerprint);
  process.exit(0);
}

const op = String(opts.op || (opts._[1] === 'list' ? 'list' : opts._[1] === 'search' ? 'search' : opts._[1] === 'write' ? 'write' : 'read'));
const pathArg = opts.path || opts._[0];
const readTicket = opts.ticket || (opts._[1] && !['list', 'search', 'write'].includes(opts._[1]) ? opts._[1] : TICKET);
const ticket = op === 'write' ? (opts.ticket !== undefined ? String(opts.ticket) : '') : readTicket;
const query = opts.query || '';
let writeBody = null;
if (op === 'write') {
  if (!pathArg) { console.error('write needs --path <lane path> and --file <local file> or --content <text>'); process.exit(2); }
  const hasFile = typeof opts.file === 'string';
  const hasContent = typeof opts.content === 'string';
  if (hasFile === hasContent) { console.error('write needs exactly one of --file <local file> or --content <text>'); process.exit(2); }
  if (hasFile) {
    writeBody = { content_base64: readFileSync(opts.file).toString('base64') };
  } else {
    writeBody = { content: String(opts.content) };
  }
} else if (op === 'list') {
  if (!pathArg) { console.error('usage: node buffy-read.mjs <path> [ticket] | --op list --path <dir> | --op search --path <dir> --query <text>'); process.exit(2); }
} else if (op === 'search') {
  if (!pathArg || !query) { console.error('search needs --path <dir> and --query <text>'); process.exit(2); }
} else if (!pathArg) {
  console.error('usage: node buffy-read.mjs <path> [ticket]');
  console.error('       node buffy-read.mjs --op list --path <dir>');
  console.error('       node buffy-read.mjs --op search --path <dir> --query <text>');
  console.error('       node buffy-read.mjs --op write --ticket <ticket> --path <lane path> --file <local file>');
  process.exit(2);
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

const routePath = op === 'list' ? '/door/list' : op === 'search' ? '/door/search' : op === 'write' ? '/door/write' : '/door/read';
const bodyObj = { op, path: pathArg, ticket };
if (op === 'search') bodyObj.query = query;
if (op === 'write') Object.assign(bodyObj, writeBody);
const body = JSON.stringify(bodyObj);
const canonical = 'POST\n' + routePath + '\n\n' + body;
const signature = sign(null, Buffer.from(canonical, 'utf8'), privateKey).toString('base64');
const nonce = randomBytes(16).toString('hex');
const now = String(Math.floor(Date.now() / 1000));

try {
  const base = await resolveBaseUrl();
  const r = await fetch(base + routePath, {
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
  console.log(text);
  process.exit(r.ok ? 0 : 1);
} catch (e) {
  console.error('buffy-read: ' + e.message);
  process.exit(1);
}
