// two small games that play themselves
const SIZE = 3;

function emptyBoard() {
  return Array.from({ length: SIZE }, () => Array(SIZE).fill('.'));
}

function winner(board) {
  for (let i = 0; i < SIZE; i++) {
    if (board[i][0] !== '.' && board[i][0] === board[i][1] && board[i][1] === board[i][2]) {
      return board[i][0];
    }
    if (board[0][i] !== '.' && board[0][i] === board[1][i] && board[1][i] === board[2][i]) {
      return board[0][i];
    }
  }
  if (board[1][1] !== '.') {
    if (board[0][0] === board[1][1] && board[1][1] === board[2][2]) return board[1][1];
    if (board[0][2] === board[1][1] && board[1][1] === board[2][0]) return board[1][1];
  }
  return '';
}

function play(moves) {
  const board = emptyBoard();
  let player = 'X';
  let turn = 0;
  for (const [row, col] of moves) {
    turn++;
    board[row][col] = player;
    const won = winner(board);
    if (won) {
      console.log(`${won} wins in turn ${turn}`);
      break;
    }
    player = player === 'X' ? 'O' : 'X';
  }
  board.forEach((row) => console.log(row.join(' ')));
}

play([[0, 0], [1, 1], [0, 1], [2, 2], [0, 2]]);

// the number guessing game, with halves
function guess(secret, low = 1, high = 100) {
  let tries = 0;
  while (low <= high) {
    const middle = Math.floor((low + high) / 2);
    tries += 1;
    if (middle === secret) {
      return tries;
    } else if (middle < secret) {
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }
  return -1;
}
for (const secret of [50, 1, 77, 200]) {
  const t = guess(secret);
  console.log(secret, t === -1 ? 'not found' : `found in ${t}`);
}

const scores = { ana: 12, ben: 7, cleo: 15 };
const best = Object.entries(scores).sort((a, b) => b[1] - a[1]);
best.forEach(([name, score], i) => {
  console.log(`${i + 1}. ${name} ${score}`);
});
const total = Object.values(scores).reduce((a, b) => a + b, 0);
console.log(`Total ${total}, average ${(total / 3).toFixed(1)}`);
let countdown = '';
for (let i = 5; i > 0; i--) {
  countdown += i + (i > 1 ? '...' : '!');
}
console.log(countdown);
const matrix = [[1, 2, 3], [4, 5, 6]];
const turned = matrix[0].map((_, c) => matrix.map((row) => row[c]));
turned.forEach((row) => console.log(row.join(' ')));
