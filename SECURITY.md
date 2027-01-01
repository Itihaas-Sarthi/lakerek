# Safety problems

Did you find a way to break into something made with Lakerek, or to make Lakerek itself do harm? Please tell it in private first, so it can be
fixed before everyone knows.

## How to tell it

On the page of this repository, open **Security** and press **Report a vulnerability**. Only the people who look after Lakerek can read what you write there.
Please don't open a normal issue for it, because everyone can read those.

Helpful things to put in:

- the smallest program that shows it
- what happens, and what should happen
- `lakerek` on its own shows the version in its first line. Which one do you have, and on which system?

Don't try it on somebody else's server, and don't put real passwords or real people's data in the report.

## What happens then

One person makes Lakerek, so there's no promise about how many days it takes. A real problem is fixed in the newest version, and
[what changed](CHANGELOG.md) says so. Your name goes with it if you'd like that. There's no money for reports.

## Which versions

Only the newest version gets fixes. Programs you built before keep the old code inside them, so build them again after an update.

## What counts

- A Lakerek program that can be broken into although it was written the way the pages here say: signing in, `must_be`, cookies, `lock`, `share`, `limit`, the
  database words, the line to PostgreSQL, the words for clouds.
- `allow` that lets something through, or a proof that says PROVEN when it isn't true.
- Opening, checking or fixing a `.lak` file that does something to your computer. Running one can, of course: it's a program. Only run programs from people you trust.
- The files `lakerek ship` makes, when they leave something open.

A slip in your own program isn't one of these, but `lakerek audit` may find it for you.

Nobody from outside has checked Lakerek's safety yet. Think of that before you use it for something important: [Lakerek at work](docs-companies.md) has more about it.
