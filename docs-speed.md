# How fast is Lakerek?

A Lakerek program becomes a real program for your computer, through Rust. So plain sums run at about the speed of Rust, and version 3
gives long loops to every core by itself.

## Measured

On a laptop with 16 threads (Ryzen 9 8945H, Windows), in seconds. Less is better.

| program | Lakerek 3.0 | Lakerek 2.2 | plain Rust, one core |
|---|---|---|---|
| primes below 2 million, by trying every divisor | 0.08 | 1.55 | 0.48 |
| a Mandelbrot of 800 by 800 | 0.05 | 0.37 | 0.23 |
| Collatz up to 3 million | 0.33 | 4.6 | 0.57 |
| two tables of 300 by 300, multiplied | 0.05 | 0.79 | 0.05 |
| `fib(38)`, a function that calls itself | 0.28 | 6.0 | 0.15 |

How to read this honestly:

- In the first three rows Lakerek uses every core and the Rust program uses one. That isn't Lakerek being faster than Rust. Rust that uses all the cores would be
  faster than Lakerek here too. The difference is that you didn't have to write anything for it.
- On one core, well-written Rust is still 1.5 to 3 times faster for programs full of calls, like `fib`, and for things and text.
- Calls, lists, things and dictionaries are 3 to 20 times faster than in Lakerek 2.2.
- These are small programs, on one computer. Yours will be different, so measure it.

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
