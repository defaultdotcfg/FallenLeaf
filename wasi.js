// the little of a system that clang and lld ask for, all in memory: run(module, args, files) -> {code, err, files, pages}
class Exit { constructor(c){ this.code = c; } }
const enc = new TextEncoder(), dec = new TextDecoder();
export async function run(module, args, files, out = null){
  const fs = new Map(), ino = new Map(), folders = new Set(['']); let err = '', inst, last = 1n;
  const norm = p => { const o = []; for (const s of p.split('/')) if (s === '..') o.pop(); else if (s && s !== '.') o.push(s); return o.join('/'); };
  const up = p => { for (let i = p.lastIndexOf('/'); i > 0; i = p.lastIndexOf('/', i - 1)) folders.add(p.slice(0, i)); };
  const put = (p, d) => { fs.set(p, d.read ? { s: d, n: d.size } : { d, n: d.length }); up(p); };
  for (const [k, v] of files) put(norm(k), v);
  const id = p => { if (!ino.has(p)) ino.set(p, last++); return ino.get(p); };
  const fds = [{ t: 2 }, { t: 2 }, { t: 2 }, { t: 3, p: '' }];
  const V = () => new DataView(inst.exports.memory.buffer), B = () => new Uint8Array(inst.exports.memory.buffer);
  const str = (p, n) => dec.decode(B().slice(p, p + n));
  const stat = (o, t, p, n) => { const v = V(); B().fill(0, o, o + 64); v.setBigUint64(o, 1n, true); v.setBigUint64(o + 8, id(p), true); v.setUint8(o + 16, t); v.setBigUint64(o + 24, 1n, true); v.setBigUint64(o + 32, BigInt(n), true); return 0; };
  const at = (fd, p, n) => { const s = str(p, n); return norm(s.startsWith('/') ? s : (fds[fd]?.p || '') + '/' + s); };
  const grow = (f, n) => { if (n > f.d.length){ const d = new Uint8Array(Math.max(n, f.d.length * 2, 65536)); d.set(f.d.subarray(0, f.n)); f.d = d; } };
  const read = (f, iov, k, pos, out) => { const v = V(), b = B(); let got = 0; for (let i = 0; i < k; i++){ const p = v.getUint32(iov + 8 * i, true), n = Math.min(v.getUint32(iov + 8 * i + 4, true), Math.max(0, f.n - pos)); if (n) b.set(f.s ? f.s.read(pos, n) : f.d.subarray(pos, pos + n), p); pos += n; got += n; } v.setUint32(out, got, true); return got; };
  const trace = globalThis.WASI_TRACE; const args_ = [...args].map(a => enc.encode(a + '\0')), env = [enc.encode('PWD=/\0')];
  const sizes = l => (c, s) => { V().setUint32(c, l.length, true); V().setUint32(s, l.reduce((a, x) => a + x.length, 0), true); return 0; };
  const get = l => (v, b) => { for (const x of l){ V().setUint32(v, b, true); B().set(x, b); v += 4; b += x.length; } return 0; };
  const w = {
    args_get: get(args_), args_sizes_get: sizes(args_), environ_get: get(env), environ_sizes_get: sizes(env),
    clock_time_get: (i, p, o) => { V().setBigUint64(o, BigInt(Math.round((i ? performance.now() : Date.now()) * 1e6)), true); return 0; },
    fd_close: f => { if (!fds[f]) return 8; if (f > 3){ const x = fds[f]; fds[f] = null; if (out && x.w){ out(x.p, x.f.d.subarray(0, x.f.n)); fs.delete(x.p); } } return 0; },
    fd_fdstat_get: (f, o) => { const x = fds[f]; if (!x) return 8; B().fill(0, o, o + 24); V().setUint8(o, x.t); V().setUint16(o + 2, x.a ? 1 : 0, true); V().setBigUint64(o + 8, x.t === 2 ? 0x1fffffdbn : 0x1fffffffn, true); V().setBigUint64(o + 16, 0x1fffffffn, true); return 0; },
    fd_fdstat_set_flags: () => 0,
    fd_filestat_get: (f, o) => { const x = fds[f]; return x ? stat(o, x.t, x.p ?? '#' + f, x.f ? x.f.n : 0) : 8; },
    fd_filestat_set_size: (f, n) => { const x = fds[f]; if (!x?.f) return 8; n = Number(n); grow(x.f, n); if (n < x.f.n) x.f.d.fill(0, n, x.f.n); x.f.n = n; return 0; },
    fd_pread: (f, i, k, pos, o) => { const x = fds[f]; if (!x?.f) return 8; read(x.f, i, k, Number(pos), o); return 0; },
    fd_read: (f, i, k, o) => { const x = fds[f]; if (!x) return 8; if (!x.f){ V().setUint32(o, 0, true); return 0; } x.o += read(x.f, i, k, x.o, o); return 0; },
    fd_prestat_get: (f, o) => { if (f !== 3) return 8; V().setUint32(o, 0, true); V().setUint32(o + 4, 1, true); return 0; },
    fd_prestat_dir_name: (f, p) => { B()[p] = 47; return 0; },
    fd_readdir: (f, b, n, c, o) => { const x = fds[f]; if (!x) return 8; const at = x.p ? x.p + '/' : '', seen = new Map();
      for (const k of folders) if (k && k.startsWith(at)){ const m = k.slice(at.length).split('/')[0]; if (m) seen.set(m, 3); } for (const k of fs.keys()) if (k.startsWith(at)){ const r = k.slice(at.length); if (!r.includes('/')) seen.set(r, 4); }
      const l = [...seen], out = new Uint8Array(n), w = new DataView(out.buffer); let p = 0;
      for (let i = Number(c); i < l.length && p < n; i++){ const m = enc.encode(l[i][0]), h = new DataView(new ArrayBuffer(24)); h.setBigUint64(0, BigInt(i + 1), true); h.setBigUint64(8, id(at + l[i][0]), true); h.setUint32(16, m.length, true); h.setUint8(20, l[i][1]);
        for (const piece of [new Uint8Array(h.buffer), m]){ const q = piece.subarray(0, n - p); out.set(q, p); p += q.length; } }
      B().set(out.subarray(0, p), b); V().setUint32(o, p, true); return 0; },
    fd_seek: (f, d, how, o) => { const x = fds[f]; if (!x) return 8; if (!x.f) return 70; x.o = Number(d) + (how === 0 ? 0 : how === 1 ? x.o : x.f.n); V().setBigUint64(o, BigInt(x.o), true); return 0; },
    fd_write: (f, iov, k, o) => { const x = fds[f], v = V(), b = B(); if (!x) return 8; let n = 0; for (let i = 0; i < k; i++){ const p = v.getUint32(iov + 8 * i, true), l = v.getUint32(iov + 8 * i + 4, true); if (x.f){ if (x.a) x.o = x.f.n; grow(x.f, x.o + l); x.f.d.set(b.subarray(p, p + l), x.o); x.o += l; x.f.n = Math.max(x.f.n, x.o); } else { const t = dec.decode(b.slice(p, p + l)); err += t; trace?.(t); } n += l; } v.setUint32(o, n, true); return 0; },
    path_create_directory: (f, p, n) => { folders.add(at(f, p, n)); return 0; },
    path_filestat_get: (f, l, p, n, o) => { const s = at(f, p, n), x = fs.get(s); return x ? stat(o, 4, s, x.n) : folders.has(s) ? stat(o, 3, s, 0) : 44; },
    path_open: (f, l, p, n, how, r, ri, fl, o) => { const s = at(f, p, n); let x = fs.get(s);
      if (!x && folders.has(s)){ fds.push({ t: 3, p: s }); V().setUint32(o, fds.length - 1, true); return 0; }
      if (how & 2) return x ? 54 : 44;
      if (x && (how & 5) === 5) return 20;
      if (!x){ if (!(how & 1)) return 44; put(s, new Uint8Array(0)); x = fs.get(s); } else if (how & 8){ x.d = new Uint8Array(0); x.n = 0; }
      fds.push({ t: 4, p: s, f: x, o: 0, a: fl & 1, w: !!(how & 9) }); V().setUint32(o, fds.length - 1, true); return 0; },
    path_rename: (f, p, n, g, q, m) => { const a = at(f, p, n), c = at(g, q, m); if (!fs.has(a)) return 44; fs.set(c, fs.get(a)); fs.delete(a); return 0; },
    path_unlink_file: (f, p, n) => fs.delete(at(f, p, n)) ? 0 : 44,
    path_link: () => 58, path_readlink: () => 28, path_remove_directory: () => 58, path_symlink: () => 58, poll_oneoff: () => 58, sched_yield: () => 0, fd_datasync: () => 0, fd_sync: () => 0, clock_res_get: (i, o) => { V().setBigUint64(o, 1000n, true); return 0; },
    proc_exit: c => { throw new Exit(c); },
    random_get: (p, n) => { for (let i = 0; i < n; i += 65536) crypto.getRandomValues(B().subarray(p + i, p + Math.min(n, i + 65536))); return 0; },
  };
  inst = await WebAssembly.instantiate(module, { wasi_snapshot_preview1: w }); let code = 0;
  try { inst.exports._start(); } catch (e) { if (e instanceof Exit) code = e.code; else { code = -1; err += '\n' + (e.stack || e); } }
  return { code, err, mb: inst.exports.memory.buffer.byteLength >> 20, get: p => { const x = fs.get(norm(p)); return x && x.d.subarray(0, x.n); } };
}
export function untar(b, keep){ const out = []; for (let o = 0; o + 512 <= b.length && b[o];){ const z = (i, n) => dec.decode(b.subarray(o + i, o + i + n)).replace(/\0.*$/s, ''); const n = parseInt(z(124, 12), 8) || 0, pre = z(345, 155), name = (pre ? pre + '/' : '') + z(0, 100); if (b[o + 156] === 48 && keep(name)) out.push([name, b.slice(o + 512, o + 512 + n)]); o += 512 + Math.ceil(n / 512) * 512; } return out; }
export const FLAGS = '-target aarch64-none-elf -mcpu=cortex-a57 -O2 -ffreestanding -ffp-contract=off -fno-math-errno -fPIC -fvisibility=hidden -fno-stack-protector -ffunction-sections -fno-unwind-tables -fno-asynchronous-unwind-tables -fno-vectorize -fno-slp-vectorize -fno-unroll-loops -g0 -w -resource-dir /res -I/'.split(' ');
