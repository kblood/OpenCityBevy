// Many small files in one: the form that crates/oc-platform/src/store.rs reads.

/** `entries`: [name, bytes] pairs. The four letters OCP1, the number of files, each one's name and length, then all bytes. */
export function pack(entries) {
  const number = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; };
  const head = [Buffer.from('OCP1'), number(entries.length)];
  for (const [name, bytes] of entries) { const text = Buffer.from(name); head.push(number(text.length), text, number(bytes.length)); }
  return Buffer.concat([...head, ...entries.map(([, bytes]) => bytes)]);
}
