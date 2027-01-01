# How fast is Lakerek?

A Lakerek program becomes a real program for your computer, through Rust. Since 4.1 it's about as quick as Rust that was tuned for speed:
sometimes quicker, often the same, sometimes slower. You write plain Lakerek and get it for nothing.

## Measured

On a laptop with 16 threads (Ryzen 9 8945H, Windows), in milliseconds, the best of 7 tries each. Less is better. The Rust programs are written to be quick: whole numbers of the right size, no copies, a quicker
way to look things up, and all the speed settings Rust has. Both programs give the same answers.

Some of the Rust programs use every core, and some use one. Lakerek decides that by itself. So where the Rust program uses one core, there's also a number for Lakerek held to
one core.

| program | Lakerek | tuned Rust | Lakerek takes | Lakerek on one core |
|---|---|---|---|---|
| 3 million lines put together in one text | 52 | 155 | 3.0x quicker | 52 |
| 3 million payments between 50,000 accounts | 362 | 1030 | 2.8x quicker | 365 |
| count 5 million words in a dictionary | 281 | 495 | 43% less time | 279 |
| 1,000 balls that move and bounce 20,000 times | 59 | 92 | 36% less time | 60 |
| JSON: write 400,000 orders and read them back | 155 | 224 | 31% less time | 161 |
| how different two long texts are | 590 | 841 | 30% less time | 613 |
| a Mandelbrot picture | 39 | 45 | 13% less time | (both use every core) |
| the shortest way through a maze of 25 million places | 146 | 166 | 12% less time | 150 |
| the game of life | 44 | 49 | 10% less time | 164 |
| sort 3 million numbers | 109 | 118 | 8% less time | 130 |
| split a long text and count its words | 141 | 144 | about the same | 141 |
| what fits best in a backpack | 48 | 49 | about the same | 25 |
| find primes by trying every divisor | 286 | 282 | about the same | (both use every core) |
| planets that pull at each other | 323 | 314 | about the same | 329 |
| primes up to 30 million, by crossing out | 156 | 134 | 16% more time | 141 |
| queens on a chess board | 24 | 20 | 20% more time | 23 |
| two tables of 700 by 700, multiplied | 25 | 20 | 25% more time | (both use every core) |
| the longest Collatz row | 462 | 322 | 43% more time | (both use every core) |
| 1,000 trees of small things, made and counted | 128 | 34 | 3.8x slower | (both use every core) |
| the game of life, on a grid whose sides are joined | 199 | 39 | 5.1x slower | (both use every core) |
| `fib`, a function that calls itself | 12 | 939 | 78.2x quicker * | 12 |

Without `fib`, that's 10 quicker than tuned Rust, 4 about the same and 6 slower. Held to one core where the Rust program uses one, it wins 9 times and loses 8 times.

How to read this honestly:

- **Look at the one-core numbers too.** Where Lakerek only wins with every core, a Rust program on every core could win again. You'd have to write that part yourself.
  (The backpack is quicker on one core by luck: Rust's compiler arranged that version better. We're looking into it.)
- **Where Lakerek is quicker**, it's not magic. Ready-made parts like sorting, putting text together and looking things up were made quick once, and every program gets
  them. Somebody who copies all of those ideas into their Rust program would catch up.
- **`fib` is a trick.** Lakerek sees that the function only uses what it's given, and remembers its last answers, so it doesn't work them out again. Without that it takes
  2300 ms, which is more than twice as long as Rust.
- **Where Lakerek is slower**: trees made of many small things, because each thing gets its own piece of memory, and grids where a place holds a tiny number, because
  Lakerek gives every number 8 bytes and the Rust program uses 1.
- These are small programs, on one computer. Yours will be different, so measure it.

All of them are in [`tests/speed`](tests/speed), in both languages. To run them yourself (it needs [node](https://nodejs.org)):

```
node tests/speed/compare.mjs
```

### Starting

A small program is ready in 1 to 2 seconds the first time, and it starts at once after that, until you change it. A big program takes longer: Rust does a lot of work to
make it quick.

## Measure your own

```
lakerek time shop.lak
```

It says how long the program ran, without the time to build it. Run it a few times, because the first time is often slower. For one part of a program:

```lakerek
began = seconds
total = 0
loop 5000000, total += count % 7
print("{total} in {seconds - began:.2f} seconds")
```

## Loops on every core

When no round of a loop needs anything from another round, Lakerek cuts the loop in pieces and gives each core some of them. You write nothing for it.
The answers are put together in order, so they're exactly the same as one by one. `examples/all_cores.lak` has more of these.

```lakerek
function steps_of n as number gives number =
  steps = 0
  loop while n > 1
    n = if n % 2 = 0 then n / 2 else n * 3 + 1
    steps += 1
  end loop
  return steps
end function

best = 0
who = 0
loop 1000000
  steps = steps_of(count + 1)
  if steps > best
    best = steps
    who = count + 1
  end if
end loop
print(who, best)
```

What a round may do:

- work things out, with its own variables and with functions that only use what they're given
- add whole numbers to a total, or count
- keep the best one: `if x > best, best = x`, and what goes with it
- add to a list
- look things up in a list of numbers or text that nobody changes in the loop

What keeps a loop on one core:

- a round that needs something from the round before, like `money = money * 1.05`
- adding up numbers with decimals. Computers round those a tiny bit, so another order could give another last digit
- `loopend` or `return` in the loop, because the later rounds may not be needed
- printing, drawing, files, the internet, the database, `random`
- things and dictionaries, because everyone shares them
- a program with `serve` or `start`. A server already uses its cores for [many visitors](docs-servers.md#many-visitors-at-once)
- a short loop. Lakerek tries a few rounds first, and only wakes the other cores when it's worth it

If something goes wrong in a round, the loop runs again one by one, so you see the first mistake and not just any.

Pages run on one core.

### Turning it off

```
LAKEREK_ONE=1 lakerek build shop.lak
```

(In PowerShell: `$env:LAKEREK_ONE = 1` first.) The program that comes out uses one core for its loops. Handy when it has to leave room for others, or to see how much the sharing helps.

### Saying it yourself

`together(work, items)` runs a function of yours on every item of a list, on every core. Use it when the loop is one that Lakerek
can't see through, like one that asks many web addresses. It's in [the README](README.md#using-every-core-together).

## When it's too slow

1. **Measure first.** Put `seconds` around the parts. It's nearly always one of them.
2. **Ask the database for less.** `db_read(order, "where day = ?", day)` is much quicker than reading everything and using `only`. An index helps when the table is big.
3. **Look for a loop inside a loop** over the same big list. A dictionary finds something at once.
4. **Give a function kinds**, like `n as number gives number`. It's clearer too.
5. **Keep answers** with `remember function`, when the same question comes back often.
6. **Write that one part in Rust or C** and [import it](README.md#c-c-rust-and-javascript-files).
