// small jobs with words
function capitalize(word) {
  return word.charAt(0).toUpperCase() + word.slice(1).toLowerCase();
}

const titleCase = (text) => text.split(' ').map(capitalize).join(' ');

function countWords(text) {
  const counts = {};
  text
    .toLowerCase()
    .replace(/[.]/g, '')
    .split(' ')
    .forEach((w) => {
      counts[w] = (counts[w] || 0) + 1;
    });
  return counts;
}

function isPalindrome(text) {
  const clean = text.toLowerCase().replace(/ /g, '');
  return clean === clean.split('').reverse().join('');
}

function caesar(text, shift) {
  let out = '';
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    if (code >= 97 && code <= 122) {
      out += String.fromCharCode(((code - 97 + shift) % 26) + 97);
    } else {
      out += text[i];
    }
  }
  return out;
}

function fizz(n) {
  if (n % 15 === 0) return 'FizzBuzz';
  if (n % 3 === 0) return 'Fizz';
  if (n % 5 === 0) return 'Buzz';
  return String(n);
}

console.log(titleCase('the qUICK brown fox'));
const counts = countWords('the cat and the dog and the bird');
for (const [word, n] of Object.entries(counts)) {
  console.log(`${word} ${'*'.repeat(n)}`);
}
console.log(isPalindrome('never odd or even'), isPalindrome('hello'));
const secret = caesar('attack at dawn', 3);
console.log(secret, '->', caesar(secret, 23));

const line = [];
for (let i = 1; i <= 15; i++) {
  line.push(fizz(i));
}
console.log(line.join(' '));

const words = ['pear', 'fig', 'banana', 'kiwi'];
words.sort();
console.log(words.join(','), words.indexOf('fig'), words.includes('plum'));
words.sort((a, b) => a.length - b.length || a.localeCompare(b));
console.log(words.join(','));
let n = 5;
let factorial = 1;
while (n > 1) {
  factorial *= n;
  n--;
}
console.log('5! =', factorial);
console.log('-7 % 3 =', -7 % 3, 'floor', Math.floor(-7 / 2), 'round', Math.round(2.5), Math.round(-2.5));
console.log('abc'.toUpperCase().split('').join('-'), 'hello world'.indexOf('world'), 'hello'.slice(-3));
