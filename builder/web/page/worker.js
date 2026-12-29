// one job at a time, off the page's thread: convert, compile or link
import { run, FLAGS } from './wasi.js';
let clang, heads;
const answer = (id, body, move = []) => postMessage({ id, ...body }, move);
// a file on the person's disk, read a piece at a time
function source(file){ const r = new FileReaderSync(), P = 1 << 20; let at = -1, piece;
  const get = (o, n) => new Uint8Array(r.readAsArrayBuffer(file.slice(o, o + n)));
  return { size: file.size, read(o, n){ if (n > P) return get(o, n); const k = Math.floor(o / P); if (Math.floor((o + n - 1) / P) !== k) return get(o, n); if (k !== at){ piece = get(k * P, P); at = k; } return piece.subarray(o - k * P, o - k * P + n); } }; }
// the few functions too big to be optimized in reasonable time
const eased = t => t.replace(/^void \w+\(Context \*ctx\) \{\n[\s\S]*?^\}/gm, f => { const n = f.split('\n').length; return n > 50001 || n > 20001 && f.split('case ').length > 1001 ? '__attribute__((optnone,noinline)) ' + f : f; });
const jobs = {
  async start({ m, h }){ clang = m; heads = h; return {}; },
  async convert({ m, file }, id){
    const r = await run(m, ['conversor', '/update.cia', '/out'], [['update.cia', source(file)]], (p, d) => { if (p.startsWith('out/')) answer(id, { made: p.slice(4), blob: new Blob([d]) }); });
    return { code: r.code, err: r.err, mb: r.mb }; },
  async compile({ name, blob }){
    let src = new Uint8Array(await blob.arrayBuffer());
    if (src.length > 1 << 20 && name !== 'entries.c') src = new TextEncoder().encode(eased(new TextDecoder().decode(src)));
    const r = await run(clang, ['clang', ...FLAGS, '-c', '/' + name, '-o', '/o.o'], [...heads, [name, src]]), o = r.get('o.o');
    return { code: r.code, err: r.err.slice(0, 2000), mb: r.mb, ...(r.code || !o ? { obj: null } : { obj: new Blob([o]), kept: await new Response(new Blob([o]).stream().pipeThrough(new CompressionStream('gzip'))).blob() }) }; },
  // the title itself at work: what has the files it goes on from, each name of its answer comes back
  async engine({ m, cci, cia, what, has }, id){
    const files = [['game.cci', source(cci)], ['update.cia', source(cia)], ['f/x', new Uint8Array(1)]];
    for (const [n, b] of has) files.push(['f/' + n, new Uint8Array(await b.arrayBuffer())]);
    let line = ''; globalThis.WASI_TRACE = t => { line += t; const k = line.lastIndexOf('\n'); const l = /feito (\d+) (\d+)\n$/.exec(line.slice(0, k + 1)); line = line.slice(k + 1); if (l) answer(id, { far: [+l[1], +l[2]] }); };
    const r = await run(m, ['retratos', ...what.map(String)], files); globalThis.WASI_TRACE = null;
    const made = ['tabela', 'nome', 'paginas', 'quadras', 'modelo', 'cena', 'v' + what[1], 'r' + what[1], 'town.bin', 'looks.bin', 'wear.bin', 'mods.bin'].map(n => [n, r.get('f/' + n)]).filter(x => x[1] && !has.some(h => h[0] === x[0])).map(([n, d]) => [n, new Blob([d])]);
    return { code: r.code, err: r.err.slice(-1500), mb: r.mb, made }; },
  // the three packs as an object the port finds by name
  async given({ m, packs }){
    const files = [], text = ['.section .rodata.given,"a"'], sizes = [];
    for (const n of ['town', 'looks', 'wear', 'mods']){ const d = new Uint8Array(await packs[n + '.bin'].arrayBuffer()); files.push([n, d]); sizes.push(d.length); text.push('.balign 16', '.globl given_' + n, '.hidden given_' + n, 'given_' + n + ':', '.incbin "/' + n + '"'); }
    text.push('.balign 8', '.globl given_sizes', '.hidden given_sizes', 'given_sizes:', '.quad ' + sizes.join(', '), '');
    const r = await run(m, ['clang', '-target', 'aarch64-none-elf', '-c', '/given.s', '-o', '/o.o'], [...files, ['given.s', new TextEncoder().encode(text.join('\n'))]]), o = r.get('o.o');
    return { code: r.code, err: r.err.slice(0, 2000), obj: r.code || !o ? null : new Blob([o]) }; },
  async link({ m, args, files }){
    const all = []; for (const [n, b] of files) all.push([n, new Uint8Array(await b.arrayBuffer())]);
    const r = await run(m, args, all), o = r.get('jogo.elf'); all.length = 0;
    return { code: r.code, err: r.err.slice(0, 4000), mb: r.mb, elf: o ? new Blob([o]) : null }; },
};
onmessage = async ({ data }) => { try { answer(data.id, { done: 1, ...(await jobs[data.job](data, data.id)) }); } catch (e) { answer(data.id, { done: 1, code: -9, err: String(e?.stack || e) }); } };
