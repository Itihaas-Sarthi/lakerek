# What stays the same

## The promise

A program that works in 4.0 keeps working in every 4.x, and does the same. You can always take the newest 4.x without changing your program.

A version has three numbers, like 4.1.2:

- the last one goes up for repairs
- the middle one goes up for new words and features. Old programs don't notice
- the first one goes up when old programs may have to change. That happened from 3 to 4, when counting moved from 1
  to 0. The next one would be Lakerek 5, and [what changed](CHANGELOG.md) will say what to do

## What counts as breaking it

These won't happen in 4.x:

- a program without mistakes gets one, or does something else than before
- a word goes away, or takes or gives something else
- the way `saved` values, a SQLite table made from a thing, or `packages/lock.txt` are written changes, so that old ones can't be read
- a command like `lakerek test` goes away, one of its options does, or the number it ends with means something else
- an address the server makes by itself, like `/health`, `/docs` or `/openapi.json`, goes away

A new word is never a problem: a name of your own always wins over a word of Lakerek's.

## What may change

- **The words of a message.** Mistakes get clearer. Don't let a program depend on the exact words. For problems, use `problem_kind()`.
- **More things that are worth a look.** With `strict rules` those are mistakes, so a new Lakerek can find something new there. That's what strict rules are for. The same goes for `lakerek audit`.
- **Speed**, and how a loop is shared out over the cores. The answers stay the same.
- **The Rust and JavaScript** that Lakerek makes. Look at it if you like, but don't build on it.
- **The files from `lakerek ship`.** They follow what Docker, Kubernetes, Amazon and Azure want at that moment.
- **A safety repair.** If something isn't safe, it's closed, even if a program used it. What changed will say so.
- **A plain slip in Lakerek**, like a wrong answer. It's repaired, and written down.
- **Things outside.** Other people's clouds, browsers and libraries change when they want.

## Say what you need

```lakerek
needs lakerek 4
print("this program is for Lakerek 4")
```

With `needs lakerek 4` at the top, someone with an older Lakerek reads what's wrong. `needs lakerek 4.1` works too. Lakerek 2.2 and older don't know this line
yet, so there it's an ordinary mistake.

For a build that has to be the same next year, keep the Lakerek you used next to your program, and [lock your packages](docs-tests-and-safety.md#packages-stay-the-same).

## Who keeps this promise

One person makes Lakerek. This is what they mean to do, not a contract.
