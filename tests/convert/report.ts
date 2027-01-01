// a sales report with types
enum Region {
  North = 'north',
  South = 'south',
}

interface Sale {
  region: Region;
  product: string;
  units: number;
  price: number;
  note?: string;
}

const sales: Sale[] = [
  { region: Region.North, product: 'chair', units: 4, price: 49.5 },
  { region: Region.South, product: 'desk', units: 1, price: 220, note: 'scratched' },
  { region: Region.North, product: 'lamp', units: 10, price: 15.25 },
  { region: Region.South, product: 'chair', units: 6, price: 49.5 },
];

const money = (n: number): string => `$${n.toFixed(2)}`;

function totalFor(region: Region): number {
  let total = 0;
  for (const sale of sales) {
    if (sale.region !== region) continue;
    total += sale.units * sale.price;
  }
  return total;
}

function unitsByProduct(list: Sale[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const { product, units } of list) {
    out[product] = (out[product] ?? 0) + units;
  }
  return out;
}

for (const region of [Region.North, Region.South]) {
  console.log(region.toUpperCase().padEnd(7) + money(totalFor(region)).padStart(10));
}
const units = unitsByProduct(sales);
Object.keys(units)
  .sort()
  .forEach((name) => console.log(`${name}: ${units[name]}`));

const noted = sales.filter((s) => s.note);
console.log(noted.length, 'with a note:', noted.map((s) => s.note).join('; '));

class Matrix {
  constructor(private readonly rows: number[][]) {}

  times(k: number): Matrix {
    return new Matrix(this.rows.map((row) => row.map((v) => v * k)));
  }

  sum(): number {
    return this.rows.map((row) => row.reduce((a, b) => a + b, 0)).reduce((a, b) => a + b, 0);
  }

  toString(): string {
    return this.rows.map((r) => r.join(' ')).join('\n');
  }
}
const m = new Matrix([
  [1, 2],
  [3, 4],
]);
console.log(`${m.times(3)}`);
let big: number = 1;
for (let i = 0; i < 20; i += 5) {
  big *= i + 1;
}
console.log(big, big > 1000 && big < 2000 ? 'in range' : 'out of range');
