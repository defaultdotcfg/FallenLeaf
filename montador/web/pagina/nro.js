// an ELF of three segments into an NRO w/ its icon and its name card
export async function nro(blob, icon, nacp){
  const elf = new Uint8Array(await blob.arrayBuffer()), v = new DataView(elf.buffer), al = x => Math.ceil(x / 4096) * 4096, u = o => Number(v.getBigUint64(o, true));
  const segs = []; for (let i = 0, p = u(32); i < v.getUint16(56, true); i++, p += 56) if (v.getUint32(p, true) === 1) segs.push({ off: u(p + 8), va: u(p + 16), fs: u(p + 32), ms: u(p + 40) });
  if (segs.length !== 3) throw Error('o ELF tem ' + segs.length + ' partes');
  const end = al(segs[2].va + segs[2].fs), out = new Uint8Array(end), w = new DataView(out.buffer);
  for (const s of segs) out.set(elf.subarray(s.off, s.off + s.fs), s.va);
  out.set([0x4e, 0x52, 0x4f, 0x30], 16); w.setUint32(20, 0, true); w.setUint32(24, end, true); w.setUint32(28, 0, true);
  segs.forEach((s, i) => { w.setUint32(32 + 8 * i, s.va, true); w.setUint32(36 + 8 * i, al(s.fs), true); });
  w.setUint32(56, Math.max(0, al(segs[2].va + segs[2].ms) - end), true); w.setUint32(60, 0, true); out.fill(0, 64, 128);
  for (let i = 0, p = u(40); i < v.getUint16(60, true); i++, p += 64){ const o = u(p + 24), z = u(p + 32); if (v.getUint32(p + 4, true) === 7 && v.getUint32(o + 8, true) === 3 && v.getUint32(o + 12, true) === 0x554e47) out.set(elf.subarray(o + 16, o + 16 + Math.min(32, z - 16)), 64); }
  const a = new DataView(new ArrayBuffer(56)); a.setUint32(0, 0x54455341, true); [56, icon.length, 56 + icon.length, nacp.length, 0, 0].forEach((x, i) => a.setBigUint64(8 + 8 * i, BigInt(x), true));
  return new Blob([out, a.buffer, icon, nacp], { type: 'application/octet-stream' });
}
