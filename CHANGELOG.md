# What changed

The newest version is at the top. What's promised between versions is in [VERSIONS.md](VERSIONS.md).

## 4.2.1

- `dictionary(pizza = 200, burger = 150)` works. A name with a space needs quotes: `dictionary("ice cream" = 90)`. The way with commas, `dictionary("pizza", 200)`, still works too.
- `menu = (pizza = 200, burger = 150)` now says that names with values go in a `dictionary`, and `lakerek fix` puts it right. Before, it said a `)` was missing.
- `add 50 to bill` and `take 20 from bill` work on numbers, and `add "!" to greeting` on text. Before, `add` was only for lists.
- Better colours in code editors: each kind of function has its own (showing, asking, changing, making, working out, files, drawing), and so do the names in a dictionary. Your own names stay plain.
- In code editors, a mistake shows after the end of the line, never inside your code, and only 5 seconds after you left that line. And there is a **New Lakerek file** choice under File > New File.

## 4.2

**Ready-made looks and movements, so a nice page needs no CSS.** Write them at the end of a line: `card lift glow appear`.

- Parts of a page: `menu` (folds away on a phone), `hero`, `section`, `footer`, `grid 3`, and `button "Shop" goes to "/shop.html"`.
- 31 looks: `glow`, `glass`, `outline`, `lift`, `grow`, `appear`, `letters`, `float` and more. Nothing moves for people who asked for less movement.
- Seven more themes, and your own colours: `theme "dark" "#ff6b00"`. A theme can stand above the page too.
- In a `look`: `look card` without quotes, `glow orange when hovered`, `round corners 18`, `3 across`, `appear when seen`.
- `examples/easy_site.lak` is a whole page in 64 lines. The same page is about 240 lines of HTML, CSS and JavaScript.

## 4.1.1

One mistake on web pages. Please update if you have 4.1 and make pages.

- A page that used `lower`, `trim`, `max`, `mix`, `seconds` or `letter_from` could stop with "is not defined". It happened when the page didn't also use the word that shares a
  line with it inside Lakerek, like `min` for `max`. `examples/shapes3d.lak` was one of them. Programs that aren't pages never had it.

## 4.1

**About as quick as tuned Rust.** There are 21 small programs in [`tests/speed`](tests/speed), each one in Lakerek and in Rust that was written to be quick, and [the speed page](docs-speed.md) has all the numbers, also where Lakerek loses. You don't have to change anything in your programs:

- Numbers that are always whole run as whole numbers, which computers are much quicker at. A function that isn't sure tries it that way first, and starts again with
  decimals when a number gets too big.
- Tables that are multiplied, grids, and loops that fill a list run on every core, and many places at a time.
- Text, `split`, `join`, sorting, dictionaries, things and JSON are quicker. Ten of those programs were also measured with 4.0: each one runs 2 to 60 times quicker now, and one
  that counts the words of a long text went from 20 seconds to 0.14.
- A function that calls itself more than once remembers its last answers, when it only uses what it's given.
- A very small program is ready to run in 1.1 seconds, which was 1.5. For bigger ones it's about the same as before.

Mistakes that are gone:

- A total that got bigger than 9,007,199,254,740,992 (the biggest number where every whole number still fits) could end a little different when a loop ran on every core.
- `expect {"a": 1}["a"] = 1` works, and so do `{ }` after `if`, `and` and `not`.
- Sorting a list that has something in it that isn't a number, like endless minus endless, could stop the program. Those come last now.
- Stopping `lakerek run` also stops the program it started.

Speed never changes an answer: `node tests/odd_programs.mjs` makes up programs nobody would write, runs them the quick way and the plain way, and compares what they say.

## 4.0.1

Two mistakes that gave wrong answers. Please update if you have 4.0.

- A short counting loop in the program's own lines, one that adds up, looks for the best or adds to a list, left out its first round: `total = 0`, `loop 10`,
  `total += count + 1` gave 54. It gives 55 again. Loops with many rounds and loops inside functions were right.
- In a function with a block inside it, the lines after that block weren't looked at when deciding which numbers are always whole. A place like `names[4.5]` could
  then give a value in place of a mistake, and a function that never stops calling itself could crash without saying why.

## 4.0

**Counting starts at 0**, like in most other languages. That changes what older programs do, which is why this is Lakerek 4.

| | Lakerek 3 | Lakerek 4 |
|---|---|---|
| the first thing in a list, or the first letter | `names[1]` | `names[0]` |
| the last one | `names[-1]` | `names[-1]` |
| `count` in `loop 3`, or in a loop through a list | 1, 2, 3 | 0, 1, 2 |
| `count` in `loop 3 down` | 3, 2, 1 | 2, 1, 0 |
| `find`, `place_where` and `find_last` when it isn't there | 0 | -1 |
| the first three letters | `part(word, 1, 3)` | `part(word, 0, 3)`, which stops just before 3 |
| places 1, 2 and 3 | | `names[1 to 3]`, both ends are in it |
| put something in front | `insert(names, 1, "Jo")` | `insert(names, 0, "Jo")` |
| the first one in JSON | `dig(t, "players.1.name")` | `dig(t, "players.0.name")` |
| the first picture of `image_frame`, and of `frame_of` | 1 | 0 |

What to do with a program from Lakerek 3: look at every `count`, every `[...]`, and every word that takes or gives a place. `random(1, 6)` and pages of a
list (`page_of`) didn't change. A program that says `needs lakerek 3` gets a mistake that points here, so it can't quietly do the wrong thing.

**New**
- Words for pages, so a website needs no JavaScript of its own: `come_in`, `lean`, `tilt`, `press_rings`, `scroll_move`, `soft_wheel`, `page_progress`,
  `has_mouse`, `no_tracking`, `this_page`, `this_site`, `world_time`, `mark_page`, `browser_save`, `browser_load`, `browser_forget`, `tab_save`, `hash_parts`,
  `hide_hash`, `share_link`, and `on "saved_elsewhere name"`.
- **No empty brackets**: write `today` and `seconds` in place of `today()` and `seconds()`. Both work, and `lakerek plain file.lak` changes a whole program,
  checking that it still means exactly the same.
- A line that starts with a word gives it the whole line: `save "a.txt", first + second` and `greet "Hi " + name, 3 - 1` need no brackets.
- More ways in plain words: `"town" of order`, `all "town" of orders`, `item 0 of names`, `part of line from 0 up to 5`, `name with "-" replaced by " "`,
  `price rounded to 2`, `bigger of a and b`, `random number from 1 to 6`, `empty list`. `{ }` works like `( )`, and `lakerek plain file.lak all` writes a program without `( )` and `[ ]`.
- `visit` in a test can send headers, and `sent_text` works online too.
- **Looks**: how a page looks, in Lakerek in place of CSS. `look ".card"`, `when screen up to 600`, `movement`, and `lakerek convert style.css`.
- Words for scripts: `try_command`, `command_worked`, `command_mistake`, `try_request`, `answer_code`, `answer_header`, `ask_yes`, `delete_folder`, and a number for `quit`.
- `lakerek convert` has less to change: `names[i]`, `find` and `names[1:3]` from Python and JavaScript mean the same here.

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
