// Every line marked HARD can't be turned into Lakerek safely, so a person has to look at it
const found = 'a1b22'.match(/\d+/g); // HARD
const mixed = [1, 'two']; // this one is fine
const box = { open() { return 1; } }; // HARD
const later = new Promise((done) => setTimeout(done, 10)); // HARD
label: for (const x of [1, 2]) { // HARD
  for (const y of [1, 2]) {
    if (y === 2) continue label;
  }
}
const say = (n) => `Hi ${n}`;
console.log(say('Mia'));
