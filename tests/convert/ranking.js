// a ranking with two keys: the most first, and the same ones from a to z
const rows = [
  { name: 'dog', n: 2 },
  { name: 'cat', n: 2 },
  { name: 'eel', n: 1 },
  { name: 'cow', n: 3 },
  { name: 'bird', n: 2 },
];
const order = [...rows].sort((a, b) => b.n - a.n || a.name.localeCompare(b.name));
for (const r of order) console.log(r.name, r.n);
rows.sort((a, b) => b.n - a.n);
console.log(rows.map((r) => r.name).join(', '));
rows.sort((a, b) => a.n - b.n || b.name.localeCompare(a.name));
console.log(rows.map((r) => r.name).join(', '));
