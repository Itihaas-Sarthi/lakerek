// a shopping cart
const TAX_RATE = 0.18;

class Product {
  constructor(name, price, category = 'other') {
    this.name = name;
    this.price = price;
    this.category = category;
  }

  priceWithTax() {
    return this.price * (1 + TAX_RATE);
  }
}

class Cart {
  constructor() {
    this.lines = [];
    this.discount = 0;
  }

  add(product, quantity = 1) {
    const line = this.lines.find((l) => l.product === product);
    if (line) {
      line.quantity += quantity;
    } else {
      this.lines.push({ product, quantity });
    }
    return this.lines.length;
  }

  get count() {
    return this.lines.reduce((sum, l) => sum + l.quantity, 0);
  }

  total() {
    let sum = 0;
    for (const line of this.lines) {
      sum += line.product.priceWithTax() * line.quantity;
    }
    return sum * (1 - this.discount);
  }
}

const mug = new Product('Mug', 199, 'kitchen');
const lamp = new Product('Lamp', 899, 'home');
const pen = new Product('Pen', 15);
const products = [mug, lamp, pen];

const cart = new Cart();
cart.add(mug, 2);
cart.add(pen, 10);
cart.add(mug);
cart.discount = 0.1;

console.log(`${cart.count} things in the cart`);
cart.lines.forEach((line, i) => {
  const cost = line.product.price * line.quantity;
  console.log(`${i + 1}. ${line.product.name.padEnd(8)} x${line.quantity}  ${cost.toFixed(2).padStart(9)}`);
});
console.log('Total: ' + cart.total().toFixed(2));

const cheap = products.filter((p) => p.price < 500).map((p) => p.name);
console.log('Cheap:', cheap.join(', '));
const sorted = [...products].sort((a, b) => b.price - a.price);
console.log('Dearest first: ' + sorted.map((p) => p.name).join(' > '));
console.log(products.some((p) => p.category === 'home') ? 'We sell things for the home' : 'Nothing for the home');
const prices = products.map((p) => p.price);
console.log('Highest', Math.max(...prices), 'lowest', Math.min(...prices));

const byCategory = {};
for (const p of products) {
  if (!byCategory[p.category]) {
    byCategory[p.category] = 0;
  }
  byCategory[p.category] += p.price;
}
for (const key of Object.keys(byCategory).sort()) {
  console.log(`${key}: ${byCategory[key]}`);
}
