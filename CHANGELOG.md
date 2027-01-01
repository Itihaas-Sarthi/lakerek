# What changed

The newest version is at the top. What's promised between versions is in [VERSIONS.md](VERSIONS.md).

## 3.0

**New**
- Your own names always win: variables and functions can be called `line`, `start`, `end`, `red`, `list`, `save`... `own total = 0` and `shared total = 0` say
  which one you mean.
- One function works with any kind of value, and functions can be given to other functions: `change(prices, item * 2)`.
- Calls, lists, things and dictionaries are 3 to 20 times faster. Loops where no round needs another run on every core by themselves. [Speed](docs-speed.md)
- PostgreSQL besides SQLite, `db_step` for changes to a database, and `keep_history` for who changed what. [Servers](docs-servers.md)
- Signing in with Google, Microsoft, Okta, Keycloak and others: `sign_in_with`, `signed_in`, `must_be`. Tokens of your own with `make_token`.
- `/health` and `/metrics`, logs as JSON, a number for each visit, requests on every core, and a server that stops safely.
- Files, queues, secrets and AI models at Amazon and Azure, a server as an Amazon Lambda, and `lakerek ship` for Docker, Kubernetes, Amazon and Azure.
  Checked with stand-ins, not with real accounts. [Clouds](docs-clouds.md)
- One line to paste puts Lakerek on Windows, Linux or a Mac, with everything it needs.
- Windows and 3D drawing on Linux and Mac.
- A licence: Apache 2.0 with the LLVM exception.
- Help for code editors (`lakerek editor`), and a debugger that stops at any line (`lakerek debugger`). [Editors](docs-editors.md)
- `strict rules`, `allow`, `needs lakerek 3`, `lakerek test --cover`, `before each test`, `lakerek audit`, `lakerek check --sarif`, and stand-ins for
  the internet, the clock and who's signed in. [Tests and safety](docs-tests-and-safety.md)
- `lakerek convert shop.py` turns Python, JavaScript and TypeScript into Lakerek, and marks what you have to do by hand.
- `lakerek library` makes files for C#, Rust and Go too. The Go one was never run. [Moving to Lakerek](docs-moving-to-lakerek.md)
- One way to count: `loop 10`, and `count` is the number of the round. Tips, `lakerek fix` and the lessons all write it like that.

**Look at this when your program comes from 2.2**
- A function that makes a variable before it reads it, and gives it back with `return`, now has its own, also when the main program has one with the same
  name. Before, it changed the one in the main program. If you wanted that, write `shared total = 0` in the function.
- `sort counts by value down` keeps the order of things with the same value. Before, it turned those around.
- Requests that only look things up now run beside each other. One that changes something still takes its turn.

## 2.2

- `saved best = 0` keeps a value for the next time the program runs.
- `lakerek fix` puts mistakes right for you, and `lakerek undo` takes it back.
- Buttons on the screen for games on a phone, game controllers, level maps, pictures and music.
- Tables, popups, little messages, charts, dates and photos on pages. Starter programs with `lakerek new`.
- Spreadsheets in and out, JSON as your own things, `first_where`, and lists that mix kinds.
- Checks in plain words, like `if age is at least 18`.
- For work: kinds for inputs, `gives user or nothing`, interfaces, a SQLite database, exact decimals, kinds of problems, a log, settings, private parts,
  libraries for other languages, and packages with fixed versions.

## 2.1

- `request` for any way of asking a server, with your own headers.
- Websites whose pages and server live at different addresses.
- Smoother scrolling.

## 2.0

- The playground: `lakerek play`.
- `live` values that everyone with the program open shares, and `lakerek share` with a QR code.
- Lists of anything, as deep as you like.
- Whole websites, putting a server online, C, C++, Rust and JavaScript files, and over 1,000 more words.

## 1.0

- Code that's proven right, web APIs, pages that redraw themselves, and 3D shapes.
