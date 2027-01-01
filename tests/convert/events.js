'use strict';
// a queue of jobs, a small bank and a report, the way a company's script looks
const fs = require('fs');

class Queue {
  #jobs = [];
  static made = 0;

  constructor(name) {
    this.name = name;
    Queue.made++;
  }

  push(job) {
    this.#jobs.push(job);
    return this;
  }

  next() {
    return this.#jobs.shift();
  }

  get size() {
    return this.#jobs.length;
  }

  toString() {
    return `${this.name} (${this.size})`;
  }
}

class Animal {
  constructor(name, sound) {
    this.name = name;
    this.sound = sound;
  }
  speak() {
    return `${this.name} says ${this.sound}`;
  }
}

class Dog extends Animal {
  constructor(name) {
    super(name, 'woof');
    this.tricks = [];
  }
  learn(trick) {
    this.tricks.push(trick);
  }
  speak() {
    return super.speak() + (this.tricks.length > 0 ? ' and can ' + this.tricks.join(' and ') : '');
  }
}

const queue = new Queue('mail');
queue.push('send invoice').push('write to Mia');
console.log(String(queue), Queue.made);
while (queue.size > 0) {
  console.log('Doing:', queue.next());
}

const rex = new Dog('Rex');
rex.learn('sit');
rex.learn('roll');
const animals = [new Animal('Tom', 'meow'), rex];
for (const animal of animals) {
  console.log(animal.speak());
}

const FILE = 'events-test.txt';
const lines = ['2024-01-05,rent,-900', '2024-01-09,salary,2500', '2024-02-01,food,-123.45', '2024-02-05,rent,-900'];
fs.writeFileSync(FILE, lines.join('\n'));

const rows = fs
  .readFileSync(FILE, 'utf8')
  .split('\n')
  .map((line) => {
    const [date, what, amount] = line.split(',');
    return { month: date.slice(0, 7), what, amount: Number(amount) };
  });
fs.unlinkSync(FILE);

let balance = 0;
const months = new Map();
rows.forEach((row) => {
  balance += row.amount;
  months.set(row.month, (months.get(row.month) || 0) + row.amount);
});
months.forEach((sum, month) => console.log(month, sum.toFixed(2)));
console.log(`Balance: ${balance.toFixed(2)}`);
const spent = rows.filter((r) => r.amount < 0).reduce((sum, r) => sum - r.amount, 0);
console.log('Spent', spent, 'on', new Set(rows.filter((r) => r.amount < 0).map((r) => r.what)).size, 'things');

function parseAge(text) {
  const age = parseInt(text, 10);
  if (age < 0 || age > 150) throw new RangeError(`${age} isn't an age`);
  return age;
}
for (const text of ['42', '-1', '200']) {
  try {
    console.log('Age', parseAge(text));
  } catch (err) {
    console.log(err.name + ':', err.message);
  } finally {
    console.log('checked', text);
  }
}
let n = 27;
let steps = 0;
do {
  n = n % 2 === 0 ? n / 2 : 3 * n + 1;
  steps++;
} while (n !== 1);
console.log(steps, 'steps');
