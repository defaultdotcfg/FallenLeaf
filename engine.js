// the whole way from the person's update.cia to their NRO, all in their own computer
import { untar } from './wasi.js'; import { nro } from './nro.js';
const BASE = 0x0004000000086300n, UPDATE = 0x0004000e00086300n, PICTURES = 419, PARTS = { vizinhos: 8, retratos: 42 }, MADE = 787321838;
const gz = async (f, seen) => { const r = await fetch(f); if (!r.ok) throw Error('não consegui baixar ' + f); let n = 0; const tick = new TransformStream({ transform(c, k){ seen?.(n += c.length); k.enqueue(c); } }); return new Response(r.body.pipeThrough(tick).pipeThrough(new DecompressionStream('gzip'))); };
class Hand { constructor(){ this.w = new Worker(new URL('worker.js', import.meta.url), { type: 'module' }); this.n = 0; this.on = new Map();
    this.w.onmessage = ({ data }) => { const h = this.on.get(data.id); if (!data.done) return h.each?.(data); this.on.delete(data.id); h.ok(data); };
    this.w.onerror = e => { for (const h of this.on.values()) h.no(Error(e.message || 'uma tarefa parou')); }; }
  ask(job, body = {}, each){ return new Promise((ok, no) => { const id = ++this.n; this.on.set(id, { ok, no, each }); this.w.postMessage({ job, id, ...body }); }); }
  end(){ this.w.terminate(); } }

// what's made stays in the browser: a closed page goes on from there, and the next version has it already. By what it's made from:
// "code/ID/" the compiled code, "game/ID/" what came of running the title. None of it matters: w/o it all is made again
const kept = {
  open: () => new Promise(ok => { try { const q = indexedDB.open('fallenleaf-montador', 1); q.onupgradeneeded = () => q.result.createObjectStore('o'); q.onsuccess = () => ok(q.result); q.onerror = q.onblocked = () => ok(null); } catch { ok(null); } }),
  // those of other versions or other files go
  only: (db, ids) => new Promise(ok => { if (!db) return ok(); try { const t = db.transaction('o', 'readwrite'), q = t.objectStore('o').openKeyCursor(); q.onsuccess = () => { const c = q.result; if (!c) return; if (!ids.some(id => c.key.startsWith(id))) t.objectStore('o').delete(c.key); c.continue(); }; t.oncomplete = t.onerror = t.onabort = () => ok(); } catch { ok(); } }),
  size: db => new Promise(ok => { let n = 0; if (!db) return ok(0); try { const q = db.transaction('o').objectStore('o').openCursor(); q.onsuccess = () => { const c = q.result; if (!c) return ok(n); n += c.value.size ?? 0; c.continue(); }; q.onerror = () => ok(n); } catch { ok(n); } }),
  all: (db, id) => new Promise(ok => { const m = new Map(); if (!db) return ok(m); try { const q = db.transaction('o').objectStore('o').openCursor(); q.onsuccess = () => { const c = q.result; if (!c) return ok(m); if (c.key.startsWith(id + '/')) m.set(c.key.slice(id.length + 1), c.value); c.continue(); }; q.onerror = () => ok(new Map()); } catch { ok(m); } }),
  put: (db, k, v) => { try { db?.transaction('o', 'readwrite').objectStore('o').put(v, k); } catch {} },
  drop: (db, k) => { try { db?.transaction('o', 'readwrite').objectStore('o').delete(k); } catch {} },
  clear: db => new Promise(ok => { try { const t = db.transaction('o', 'readwrite'); t.objectStore('o').clear(); t.oncomplete = t.onerror = t.onabort = () => ok(); } catch { ok(); } }),
};
/// how much is kept, in bytes, and all of it gone
export const held = async () => kept.size(await kept.open()), forget = async () => kept.clear(await kept.open());
const packed = b => new Response(b.stream().pipeThrough(new CompressionStream('gzip'))).blob(), whole = b => new Response(b.stream().pipeThrough(new DecompressionStream('gzip'))).blob();
const hex = b => [...new Uint8Array(b)].slice(0, 8).map(x => x.toString(16).padStart(2, '0')).join('');
// all of the title but what its files hold: the headers w/ the hashes of the rest, the code, and the table of the files' names, places and sizes
async function front(file){ const al = x => Math.ceil(x / 64) * 64, at = async (o, n) => new DataView(await file.slice(o, o + n).arrayBuffer()), h = await at(0, 0x200), u = i => h.getUint32(i, true);
  const n = u(0x100) === 0x4453434e ? u(0x120) * 512 : al(al(al(al(0x2020) + u(8)) + u(12)) + u(16)), files = (await at(n, 0x200)).getUint32(0x1b0, true) * 512 + 0x1000, size = files + (await at(n + files, 0x28)).getUint32(0x24, true);
  return file.slice(n, n + Math.min(size, 1 << 26)); }
// tells one file from another w/o reading all of it: its size, 256 pieces from its first to its last byte and its front. Build.cs has the same
async function mark_of(file){ const N = 256, P = 1 << 14, head = new TextEncoder().encode(file.size + '\n'), at = i => Math.floor((file.size - P) / (N - 1) * i);
  return hex(await crypto.subtle.digest('SHA-256', await new Blob([head, ...Array.from({ length: N }, (_, i) => file.slice(at(i), at(i) + P)), await front(file)]).arrayBuffer())); }
// those w/ the largest functions, which take the longest whatever their size: they go first, so that none is left alone at the end
const SLOW = '440 345 344 386 333 264 334 439 336 377 446 415 024 335'.split(' ').map(n => 'code' + n + '.c'), late = n => { const i = SLOW.indexOf(n); return i < 0 ? 99 : i; };

/// which of the two the file is, and a word for what's wrong w/ it: { kind: 'base' | 'atualizacao', word }
export async function check(file){
  const al = x => Math.ceil(x / 64) * 64, at = async (o, n) => new DataView(await file.slice(o, o + n).arrayBuffer()), no = word => ({ word });
  if (file.size < 0x4200) return no('naojogo');
  const open = n => n.getUint32(0x100, true) === 0x4843434e && (n.getUint8(0x18f) & 4), h = await at(0, 0x200);
  if (h.getUint32(0x100, true) === 0x4453434e){ // a cartridge
    const n = await at(h.getUint32(0x120, true) * 512, 0x200), id = n.byteLength === 0x200 ? n.getBigUint64(0x118, true) : 0n;
    if (n.getUint32(0x100, true) !== 0x4843434e) return no('criptografado');
    if (id !== BASE) return no('outro');
    return open(n) ? { kind: 'base', word: null } : no('criptografado'); }
  if (h.getUint32(0, true) !== 0x2020) return no('naojogo');
  const tmd = al(al(al(0x2020) + h.getUint32(8, true)) + h.getUint32(12, true)), size = h.getUint32(16, true), t = await at(tmd, size), sig = { 0: 0x240, 3: 0x240, 1: 0x140, 4: 0x140, 2: 0x80, 5: 0x80 }[t.getUint32(0) & 0xffff];
  if (!sig) return no('danificado');
  const id = t.getBigUint64(sig + 0x4c);
  if (id !== UPDATE) return no(id === BASE ? 'basecia' : 'outro');
  return open(await at(al(tmd + size), 0x200)) ? { kind: 'atualizacao', word: null } : no('criptografado');
}
export function hands(){ const cores = navigator.hardwareConcurrency || 4, gb = navigator.deviceMemory || 4; return Math.max(1, Math.min(cores > 8 ? cores - 2 : cores - 1, gb > 8 ? 14 : gb === 8 ? 10 : gb >= 4 ? 4 : 2)); }

/// tell(stage, part 0..1, text) ; gives the NRO's blob
export async function make({ base, atualizacao: file }, tell, many = hands()){
  const log = [], t0 = performance.now(), mark = s => log.push(Math.round((performance.now() - t0) / 1000) + 's ' + s);
  tell('pecas', 0, 'Baixando as ferramentas');
  const list = await (await fetch('parts/list.json')).json(), sum = Object.values(list.size).reduce((a, x) => a + x, 0), got = {}, seen = f => n => { got[f] = n; tell('pecas', Object.values(got).reduce((a, x) => a + x, 0) / sum, 'Baixando as ferramentas'); };
  const wasm = async f => WebAssembly.compileStreaming(new Response((await gz('parts/' + f, seen(f))).body, { headers: { 'content-type': 'application/wasm' } }));
  const [m, conv, play, port, tar, script, icon, nacp] = await Promise.all([wasm('fl.wasm.gz'), wasm('converter.wasm.gz'), wasm('portraits.wasm.gz'), gz('parts/port.o.gz', seen('port.o.gz')).then(r => r.blob()), gz('parts/headers.tar.gz', seen('headers.tar.gz')).then(r => r.arrayBuffer()),
    fetch('parts/link.ld').then(r => r.blob()), ...['icon.jpg', 'acnl.nacp'].map(f => fetch('parts/' + f).then(r => r.arrayBuffer()).then(b => new Uint8Array(b)))]);
  mark('peças prontas'); tell('converter', 0, 'Lendo o código do jogo');
  const heads = untar(new Uint8Array(tar), () => true), code = new Map(), first = new Hand();
  const [up, down] = [await mark_of(file), await mark_of(base)], mine = `code/${list.code}-${up}/`, played = `game/${list.engine}-${up}-${down}/`, db = await kept.open(); await kept.only(db, [mine, played]); navigator.storage?.persist?.().catch(() => {});
  const back = async id => { const m = new Map(), all = await kept.all(db, id.slice(0, -1)); await Promise.all([...all].map(async ([n, b]) => { try { m.set(n, await whole(b)); } catch {} })); return m; };
  const had = await back(mine), listed = had.get('names'); had.delete('names'); let sizes = null;
  try { sizes = new Map(JSON.parse(await listed.text())); if (![...sizes.keys()].every(n => had.has(n))) sizes = null; } catch { sizes = null; }
  if (sizes) { first.end(); mark('código do guardado, ' + sizes.size); } else {
  const c = await first.ask('convert', { m: conv, file }, ({ made, blob }) => { code.set(made, blob); tell('converter', Math.min(1, code.size / 615), 'Convertendo o código do jogo'); }); first.end();
  if (c.code) throw Error('A conversão falhou: ' + c.err.slice(-500));
  mark('convertido, ' + code.size + ' arquivos, ' + c.mb + ' MB'); if (!c.err.includes(' ' + MADE + '\n')) throw Object.assign(Error('versao'), { word: 'versao' });
  for (const [n, b] of code) if (n.endsWith('.h')) heads.push([n, new Uint8Array(await b.arrayBuffer())]);
  sizes = new Map([...code].filter(([n]) => n.endsWith('.c')).map(([n, b]) => [n, b.size])); kept.put(db, mine + 'names', await packed(new Blob([JSON.stringify([...sizes])]))); }
  for (const n of had.keys()) if (!sizes.has(n)) had.delete(n);
  const names = [...sizes.keys()].sort(), queue = names.filter(n => !had.has(n)).sort((a, b) => late(a) - late(b) || sizes.get(b) - sizes.get(a)), all = names.reduce((a, n) => a + sizes.get(n), 0), objs = had; let gone = 0, most = 0; for (const n of had.keys()) gone += sizes.get(n); if (had.size) mark('retomado com ' + had.size);
  // the title runs beside the compiler: from nothing to a town first, then in parts the villagers and the pictures, all of them kept too
  const made = await back(played), parts = [], ran = {}, most_games = Math.max(1, Math.min((navigator.deviceMemory || 4) > 8 ? 4 : 2, many >> 1)); let games = 0, failed;
  // all there is to photograph is there already, or at least what the rest starts from
  const whole_game = Object.entries(PARTS).every(([what, of]) => Array.from({ length: of }, (_, i) => made.has(what[0] + i)).every(x => x)) && made.has('modelo'); let begun = whole_game || made.has('cena');
  const share = () => { const n = Object.values(ran).reduce((a, x) => a + x, 0); return .8 * gone / all + .2 * Math.min(1, n / (PICTURES + 60 + 30)); };
  const say = () => tell('compilar', share(), [objs.size, names.length, Math.min(PICTURES, Math.round(Object.entries(ran).reduce((a, [k, x]) => a + (k[0] === 'r' ? x : 0), 0)))]);
  const cut = () => { for (const [what, of] of Object.entries(PARTS)) for (let i = 0; i < of; i++) if (made.has(what[0] + i)) ran[what[0] + i] = what[0] === 'r' ? PICTURES / of : 60 / of; else parts.push([what, i, of]); };
  if (begun){ ran.i = 30; cut(); } else parts.push(['inicio']);
  const game = async what => { const h = new Hand(), key = what[0][0] + (what[1] ?? ''), all = what[0] === 'inicio' ? 30 : what[0] === 'retratos' ? PICTURES / what[2] : 60 / what[2], needs = { inicio: [], vizinhos: ['tabela', 'nome'], retratos: ['cena'], fim: [...made.keys()].filter(k => !['nome', 'cena'].includes(k)) }[what[0]];
    try { const r = await h.ask('engine', { m: play, cci: base, cia: file, what, has: needs.map(n => [n, made.get(n)]) }, ({ far }) => { if (what[0] !== 'fim'){ ran[key] = all * far[0] / far[1]; say(); } });
      if (r.code || !r.made.length) throw Error(what.join(' ') + ': ' + r.err); for (const [n, b] of r.made){ made.set(n, b); if (what[0] !== 'fim') kept.put(db, played + n, await packed(b)); } } finally { h.end(); } };
  const nap = () => new Promise(ok => setTimeout(ok, 500));
  say();
  await Promise.all(Array.from({ length: many }, async () => { let h;
    try { while (!failed){
      if (parts.length && games < (queue.length ? most_games : Math.min(8, many))){ const what = parts.shift(); games++; try { await game(what); } finally { games--; } if (what[0] === 'inicio'){ begun = true; mark('jogo aberto'); cut(); } say(); continue; }
      const n = queue.shift();
      if (!n){ if (parts.length || !begun){ await nap(); continue; } break; }
      if (!h){ h = new Hand(); await h.ask('start', { m, h: heads }); }
      const blob = code.get(n), r = await h.ask('compile', { name: n, blob }); if (!r.obj) throw Error(n + ': ' + r.err); objs.set(n, r.obj); kept.put(db, mine + n, r.kept); code.delete(n); gone += blob.size; most = Math.max(most, r.mb); if (r.mb > 300) mark(n + ' ' + r.mb + ' MB'); say();
    } } catch (e) { failed = e; throw e; } finally { h?.end(); } }));
  mark('compilado, ' + objs.size + ' arquivos, até ' + most + ' MB cada'); tell('juntar', 0, 'Juntando tudo');
  await game(['fim']); mark('retratos e cidade, ' + ['town.bin', 'looks.bin', 'wear.bin', 'mods.bin'].map(n => made.get(n).size).join(' '));
  const own = new Hand(), given = await own.ask('given', { m, packs: Object.fromEntries(made) }); own.end(); if (!given.obj) throw Error(given.err);
  const files = names.map(n => ['obj/' + n.slice(0, -2) + '.o', objs.get(n)]), last = new Hand();
  const l = await last.ask('link', { m, args: ['ld.lld', ...list.link, '-o', 'jogo.elf', 'port.o', 'given.o', ...files.map(f => f[0])], files: [['link.ld', script], ['port.o', port], ['given.o', given.obj], ...files] }); last.end(); objs.clear();
  if (!l.elf || l.code) throw Error('A junção falhou: ' + l.err); mark('juntado, ' + l.mb + ' MB');
  tell('juntar', .8, 'Gravando o NRO'); const out = await nro(l.elf, icon, nacp); mark('NRO de ' + out.size + ' bytes'); for (const n of ['cena', 'nome']) kept.drop(db, played + n); tell('pronto', 1, 'Pronto'); return { nro: out, log };
}
