# Lakerek

A programming language in simple English that compiles to a real program for Windows, Linux or Mac
(or a web page). No AI is involved: the compiler follows fixed rules.

```
clicks = 0

page "Clicker"
  text "You clicked {clicks} times" big
  button "Click me", clicks += 1
end page
```

That's a whole program. `lakerek run` opens it in your browser.

This one is 18 lines, and it moves ([examples/planets.lak](examples/planets.lak)):

![A yellow sun with three planets going round it, drawn in 3D](docs/planets.png)

## Get it

Open a terminal and paste one line.

**Windows**

```
powershell -c "irm https://raw.githubusercontent.com/Itihaas-Sarthi/lakerek/main/install.ps1 | iex"
```

**Linux or a Mac**

```
curl -fsSL https://raw.githubusercontent.com/Itihaas-Sarthi/lakerek/main/install.sh | bash
```

It gets everything Lakerek needs, and adds it to VS Code if you have that. Then open a new terminal:

```
lakerek play
```

That opens a page where you write programs and see them run as you type, with 17 short lessons. Or read [TUTORIAL.md](TUTORIAL.md).

Paste the first line again whenever you want the newest version.

More pages: [at work](docs-companies.md), [servers](docs-servers.md), [clouds](docs-clouds.md), [speed](docs-speed.md),
[tests and safety](docs-tests-and-safety.md), [moving to Lakerek](docs-moving-to-lakerek.md), [editors](docs-editors.md),
[every easy word](WORDS.md), [what changed](CHANGELOG.md), [what stays the same](VERSIONS.md) and [reporting a safety problem](SECURITY.md).

## New in 4.2

**Ready-made looks.** Put words like `lift`, `glow` and `appear` at the end of a line, and a page looks good without any CSS. [All of them](#ready-looks)
```lakerek
page "Shop"
  title "Cubicraft" glow
  button "See the shop" goes to "/shop.html" lift
end page
```

**Names with values.** Write a menu or a price list the way you'd say it, and add numbers to a total in words.
```lakerek
menu = dictionary(pizza = 200, burger = 150)
bill = 0
loop food in words of "pizza burger"
  if food is in menu, add menu food to bill
end loop
print "Your bill is {bill}"          # Your bill is 350
```

**Calmer editors.** A mistake shows after the end of the line, 5 seconds after you left it, so it's never in your way while you type. Each kind of
function has its own colour, and File > New File has a **New Lakerek file** choice. [Editor help](#editor-help-vs-code)

## New in 4.0

**Counting starts at 0**, like in Python, JavaScript, Rust and nearly every other language. The first thing in a list is `names[0]`, and `count` goes
0, 1, 2 and up. Programs written for Lakerek 3 need a small change: [what to change](CHANGELOG.md#40).

```lakerek
names = ["Sam", "Asha", "Jo"]
print(names[0], "is first")
loop names, print(count, item)       # 0 Sam    1 Asha    2 Jo
```

**No empty brackets.** A word that takes nothing is just the word: `today`, `seconds`, `print_page`, and your own functions too. Words that take
something keep theirs: `print("hi")`, `int.input("how old are you? ")`. `today()` still works, and `lakerek plain my_program.lak` takes the
empty ones out for you.

Some things can be said in words: `"town" of order`, `item 0 of names`, `part of line from 0 up to 5`, `name with "-" replaced by " "`,
`price rounded to 2` and `bigger of a and b`. `{ }` works wherever `( )` does: `{a + b} * 2`.

## New in 3.0

**One line to install.** Paste it, and everything Lakerek needs comes with it, on Windows, Linux or a Mac. [Get it](#get-it)

**Your own names always win.** Call a variable `line`, `start`, `end`, `red` or `list` and it's yours. A `total` that a function makes and gives back
belongs to that function, so it can't change the `total` of your program by accident. [More](#your-own-names)
```lakerek
total = 100
function add_up numbers =
  total = 0
  loop numbers, total += item
  return total
end function
print(add_up([1, 2, 3]), total)      # 6 100
```

**Functions for any kind of value.** `last_of([1, 2])` and `last_of(["a", "b"])` can be the same function, and a function can be given to another
function. [More](#functions-for-any-kind-of-value)
```lakerek
function twice job, x = return job(job(x))
print(twice(item * 3, 2))            # 18
print(twice(upper, "hi"))            # HI
```

**About as quick as tuned Rust** (since 4.1). Whole numbers, text, sorting, dictionaries and tables got much quicker, and long loops use every core of the
computer by themselves, with exactly the same answers. [The real numbers](docs-speed.md), also where Lakerek loses
```lakerek
threes = 0
loop 5000000
  if count % 3 = 0, threes += 1
end loop
print(threes)
```

**Bring your old code.** `lakerek convert shop.py` turns Python, JavaScript and TypeScript into Lakerek. Anything it isn't sure about gets a note for
you to do by hand. [Moving to Lakerek](docs-moving-to-lakerek.md)

**Servers a company can use.** PostgreSQL besides SQLite, signing in with Google, Microsoft, Okta or Keycloak, health and numbers for the people who
keep it running, and requests on every core. [Servers](docs-servers.md)
```lakerek
thing note has id as number or 0, words as text
open_database setting("DATABASE", "notes.db")
sign_in_with "https://accounts.google.com", "my-app"
health_pages
when get "/notes"
  who = signed_in
  return db_read(note)
end when
serve 8080
```

**Docker, Kubernetes, Amazon and Azure.** `lakerek ship shop.lak` makes the files they need. Your program can keep files in their storage, take jobs from their queues
and ask their AI models. This was checked against stand-ins, not with real accounts yet. [Clouds](docs-clouds.md)
```lakerek
cloud_save "s3://my-bucket/today.txt", "all well"
```

**Games in a window on Linux and Mac too**, 3D and all. [More](#mac-and-linux)

**Trust.** Say what a program may touch, make small slips count as mistakes, see how much your tests ran, and put a stand-in where the internet was.
[Tests and safety](docs-tests-and-safety.md)
```lakerek
needs lakerek 4
strict rules
allow internet
function rupees_for dollars as number gives number = return dollars * dig_number(fetch("https://rates.example.com/usd"), "rate")
print(rupees_for(5))
test "with a stand-in for the bank"
  pretend "https://rates.example.com", '{"rate": 80}'
  expect rupees_for(5) = 400
end test
```

Does your program from 2.2 still work? Nearly always. [What changed](CHANGELOG.md) has the few things to look at.

## Before that

New in 2.2: [`saved best = 0`](#saved-still-there-next-time) keeps a value for the next time the program runs,
[games get buttons on a phone](#game-window) and work with a controller by themselves, [level maps](#level-maps), pictures and music,
[tables, little messages](#pages), popups, dates and photos for pages, `lakerek new myshop shop`, [spreadsheets](#spreadsheets) in and out, `first_where` finds a thing in a list,
[JSON turns into your own things](#json-as-your-own-things) in one line, Lakerek asks to [fix your mistakes for you](#lakerek-fix) when
it finds them, lists over
many lines, checks in plain words like `if age is at least 18`, `wait 2 seconds`, `return` inside `try`, much faster text, and clearer mistakes. Everything new is in `tests/version_2_2.lak`.

New in 2.0: [the playground](#the-playground), [programs people share live](#live-share-it-with-everyone),
[lists of anything](#lists-of-anything), [whole websites](#websites), [putting your program online](#put-it-online),
[C, C++, Rust and JavaScript files](#c-c-rust-and-javascript-files), and [over 1,000 more words](WORDS.md).

New in 1.0: code that's [proven right](#proven-code), [web APIs](#web-apis), [pages](#pages)
that redraw themselves, and [3D shapes](#3d) drawn by your graphics card.

## Run a program

```
lakerek play                        # the playground: write, run and learn in your browser
lakerek play game.lak               # open your own file in it (Ctrl+S saves)
lakerek share examples/live_chat.lak  # let phones and friends on your wifi join, with a QR code
lakerek run examples/hello.lak      # compile + run (reruns are instant, it caches)
lakerek run tidy.lak photos fast    # words after the file go to args
lakerek build examples/hello.lak    # makes hello.exe you can share
lakerek web examples/hello.lak      # makes hello.html that runs in any browser
lakerek prove examples/proven.lak   # prove the promises in a file
lakerek debug examples/hello.lak    # run it one line at a time
lakerek test tests/core.lak         # run the test blocks in a file
lakerek test shop.lak --cover       # and say how much of it the tests ran
lakerek audit shop.lak              # what it can touch, what it's made of, and what isn't safe
lakerek ship shop.lak               # everything Docker, Kubernetes, Amazon and Azure need to run it
lakerek time shop.lak               # run it and say how long it took
lakerek format game.lak             # tidy spacing and indenting
lakerek search game                 # find a package
lakerek get <name, link or folder>  # get a package
lakerek packages                    # list the packages you can import
lakerek check examples/hello.lak    # only look for mistakes
lakerek fix game.lak                # put the mistakes right for you. lakerek undo game.lak takes it back
lakerek check myshop                # every program in a folder at once (also: test, fix, undo and format)
```

## The playground
`lakerek play` opens a page with your program on the left and what it does on the right.
It runs again every time you stop typing. Mistakes go red with a **Fix it** button (and **Fix them all**), Tab finishes
words, Enter writes the `end loop` for you, and **Save** gives you a `.lak` file or one
`.html` page you can send to anyone. It works without internet, only this computer can open it,
and programs in it run shut in a frame of their own, so they can't touch your files.

## Mistakes, in plain English

Lakerek finds every mistake in your file, paints the bad part red, says what's
wrong and gives you the line to write instead:

```
Mistake on line 3
    3 | prnt("hello")
      | ^^^^
  I don't know the word `prnt`.
  What to do: did you mean `print`?
  Write this instead: print("hello")
```

**In VS Code** (the installer adds the Lakerek extension): open any `.lak` file. Every time you press Enter, the file is checked. Mistakes go red, with the
explanation at the end of the line. Click the lightbulb (or press Ctrl+.) to fix one, or every one at once, and press F5
or the play button to run. If `lakerek` isn't on your PATH, put where it is in the setting `lakerek.path`.

See `examples/mistakes.lak` for a file full of mistakes on purpose.

### lakerek fix
When `lakerek run`, `build`, `web`, `check` or `test` finds mistakes, it shows them as always and then asks:

```
Do you want me to fix these for you? It all happens on this computer. (y/n, or a for always)
```
Type `y` and it puts them right, shows each line as it was and as it is now, and goes on with what you asked for.
`lakerek fix game.lak` does the same without asking. There's no internet, account or key in it: Lakerek tries many small
changes to the line (a letter, a quote mark, a bracket, a missing `end if`), checks the whole program again after each one,
and keeps the smallest change that really clears the mistake.

- Type `a` and it always fixes them without asking first. `lakerek fix ask` turns that off again.
- `lakerek undo game.lak` puts the program back to how it was. It's kept in `game.before-fix.txt`.
- When two answers are just as good, like `dotx` or `doty` for `dot`, it asks you which. In a script it leaves that line alone.
- A change it can't be sure of is marked as a guess, and then the program doesn't run until you've read it.
- It fixes the files your program imports too, and every page when you make a whole website.
- It changes a name in the whole program when that's what's wrong: `list = [1, 2]` becomes `my_list` everywhere.
- It puts `page "My page"` around a program that forgot its page, and splits two instructions on one line.
- It never touches a program without mistakes, and never asks in a script (or when `LAKEREK_NO_ASK` is set).

How good is it? 3,400 working programs were each broken in one place (a wrong letter, a lost quote mark or bracket,
a missing end...), and 98% of them ran exactly as before after the fix. With three mistakes in one short program it was 83%,
and in the shop's and games' own big files, with one mistake, 46 of 52. Short programs with about a third of their words
misspelled came back right 70% of the time. Most of the others were pointed out and left for you.
It can't know what you meant, so read what it changed.

### A whole folder
`lakerek check myshop` looks at every program in the folder at once and shows which ones have mistakes. `test`, `fix`, `undo`
and `format` take a folder too:

```
lakerek check myshop
lakerek fix   myshop
lakerek undo  myshop       # every program back to before the last fix
```

### Worth a look
Some things aren't mistakes, but probably aren't what you meant. `check`, `run`, `build` and `web` point them out, and VS Code
underlines them in yellow. They never stop your program:

```
Worth a look, line 4: This loop may never end: nothing inside it changes `x`.
  Change it inside the loop, like:  x += 1
```
It looks for loops that never end, lines after a `return` or `loopend` that never run, checks that are always or never true
(`if age > 13 and age < 10`), the same check twice in one `if`, a name that's probably a typo (`odne = done + 1`), `x = x`,
dividing by 0, JSON with a slip in it, and functions nothing uses.

It also knows a lot of Python and JavaScript, so a small program from another language often turns into Lakerek:

| you wrote | it becomes |
|---|---|
| `for i in range(10):` &nbsp; `for (let i = 0; i < 10; i++) {` | `loop 10`, and `count` is the number |
| `while x > 0:` &nbsp; `while (x > 0) {` | `loop while x > 0` |
| `def add(a, b):` &nbsp; `function add(a, b) {` | `function add a, b =` |
| `elif x == 5:` &nbsp; `} else if (x === 5 && !done) {` | `else if x = 5` &nbsp; `else if x = 5 and not done` |
| `names.append("Jo")` &nbsp; `names.includes("Jo")` | `add "Jo" to names` &nbsp; `names has "Jo"` |
| `size = x > 3 ? "big" : "small"` | `size = if x > 3 then "big" else "small"` |
| `ages = {"Sam": 16}` | `ages = dictionary(Sam = 16)` |
| `big = [n * 2 for n in nums if n > 3]` | `big = each(only(nums, item > 3), item * 2)` |
| `class Dog:` with `def __init__(self, name):` | `thing Dog has name`, and its functions |
| `break` &nbsp; `continue` &nbsp; `except:` | `loopend` &nbsp; `skip` &nbsp; `if it fails` |

Lakerek counts from 0, like those languages do, so `names[i]` means the same thing.
Words inside text are never changed, also when a quote mark is missing. `null` and `None` become `nothing` where a thing goes.

In VS Code it's **Fix the mistakes in this Lakerek program** (Ctrl+Shift+P).

The computer that makes programs needs Rust. The programs it makes run on any computer with the same system, without Lakerek and without Rust.

## The whole language

```
# this is a note, Lakerek ignores it

age = 16                    # a number
name = "Sam"                # text
happy = true                # true / false

print("hello " + name)
print("age:", age)          # commas put spaces between things

if age < 12, print("ur a kid")        # one-line if

if age < 13
  print("ur a kid")
else if age < 20
  print("ur a teen")
else
  print("ur a grown up")
end if

loop 5                      # runs 5 times
  print("hi", count)        # count goes 0, 1, 2, 3, 4
end loop

loop                        # runs forever...
  age = age + 1
  loopend if age = 20       # ...until this is true
end loop

loop 10
  skip if count % 2 = 0     # go straight on to the next round
  print(count)              # 1, 3, 5, 7, 9
end loop

loop 5, print(5 - count)                           # backwards: 5, 4, 3, 2, 1
loop 4, print(count * 25)                          # in steps: 0, 25, 50, 75

loop friend in ["Sam", "Jo"], print("hey " + friend)
loop while age < 25, age += 1                      # also:  loop until age = 25

if age > 12 then print("teen") else print("kid")   # one-line if, with both halves
size = if age > 12 then "big" else "small"         # if, inside a line
if age between 13 and 19, print("teen")
swap size, name                                    # each one gets the other's value

function greet person = print("hey " + person)     # one-line function
greet "Alex"

function welcome person =                           # longer function
  print("hey " + person)
  print("welcome to my game")
end function
welcome "Sam"

function double x = x * 2                           # gives back a value
print(double 21)                                    # 42

function fact n =
  if n <= 1, return 1
  return n * fact(n - 1)
end function
```

### Proven code
Tests try a few inputs. A proof covers **every** input. Import `"proof"`, say what a
function promises, and Lakerek proves it with maths, or shows you an input that breaks it:

```
import "proof"

function bigger a, b =
  promise result >= a and result >= b
  promise result = a or result = b
  if a > b, return a
  return b
end function

print(bigger(3, 8))
```

`lakerek prove file.lak` shows the proofs. `run`, `build` and `web` prove everything first too,
and won't make a program with a broken promise.

| line | what it says |
|---|---|
| `needs amount > 0` | what must be true before the function is used |
| `promise result >= 0` | what is always true when it finishes. `result` is what it gives back |
| `always total >= 0` | inside a loop: true every time round. Lakerek works out many of these by itself |
| `shrinks high - low` | what gets smaller every time, so the loop has to stop |
| `prove x > 0` | always true at this line |

In these lines you can also use `every(nums, item > 0)`, `some(nums, item = x)`, `whole(n)`,
`sorted(nums)`, `counting(n)` (0, 1, 2...), `all_whole(nums)` and `before(me.money)`
(the value when the function started).

- **PROVEN** means: for every input that fits the `needs` lines, the function finishes, never
  crashes (no dividing by zero, no missing list places), and keeps every promise.
- `*` means it's true in exact maths, but the function uses decimals, which computers round a
  tiny bit. With whole numbers there's no `*`: numbers too big to be exact stop the program
  with a message instead of giving a wrong answer.
- Calls from code that isn't proven are checked while the program runs. A bad input stops with a message.
- Some true things are too hard to prove. Then it says "I can't prove", and a smaller `prove`
  or `always` line often helps. It never says PROVEN just because it found no mistake.
- What you have to trust: Lakerek itself, Rust or the browser, and that your promise says what you mean.
- Proven functions work with numbers, text, true/false, lists and things. Not dictionaries,
  files, the internet, Python, `try` or pages: keep those in other functions.

See `examples/proven.lak`.

### Checks
`<`  `>`  `<=`  `>=`  `=` (is equal)  `!=` (is not equal), joined with `and`, `or`, `not`.
In words: `x is 5`, `x is not 5`, `x isn't 5`, `x is over 5`, `x is under 5`, `x is at least 5`, `x is at most 5`, `x is more than 5`, `x is less than 5`, `x is between 1 and 10`, `x is in [1, 2]`, `x is not in names`.

### Maths
`+`  `-`  `*`  `/`  `%` (remainder). `+` on text joins it: `"score: " + 5`.
`score += 1` is short for `score = score + 1`. `-=`, `*=` and `/=` work too.
In words: `add 50 to bill` and `take 20 from bill`.

### Built-in words
| word | what it does |
|---|---|
| `print(a, b)` | shows things on screen |
| `ask("question? ")` | asks the user, gives back their answer as text |
| `input("question? ")` | same as `ask` |
| `int.input("question? ")` | asks for a whole number, gives back a number (asks again if they type something else) |
| `number(x)` | turns text into a number: `age = number(ask("age? "))` |
| `text(x)` | turns a number into text |
| `random(1, 10)` | a random whole number from 1 to 10 |
| `round(x)` `sqrt(x)` `abs(x)` `floor(x)` | maths |
| `sin(x)` `cos(x)` | angles, in degrees: `sin(30)` is 0.5 |
| `length(x)` | how many letters are in some text |
| `wait(2)` | pauses for 2 seconds |
| `quit` | ends the program right here |
| `list(...)` `pick(list)` | make a list, choose a random thing from it |
| `save(file, x)` `load(file)` | write to a file (missing folders are made for you), read it back (without the empty lines at its end) |
| `red(x)` ... `cyan(x)` `clear` `beep` `sound(hz, secs)` | colours and sounds |
| `split(t, ",")` `replace(t, "a", "b")` `isnumber(t)` `safe(t)` | text helpers (`safe` makes text OK to put in a web page) |
| `append(file, t)` `readlines(file)` `now` | add a line to a file, read all lines, the date and time |
| `window` `circle` `box` `line` `write` `pressed` `mousex` `mousey` `click` `rightclick` | game window |
| `camera` `cube` | 3D |
| `listen` `visitor` `method` `posted` `reply` `reply_file` `notfound` | web server |
| `dictionary(...)` `keys(d)` | dictionaries |
| `part(x, 1, 4)` | a piece of text or a list, from place 1 up to place 4, without place 4 itself |
| `sort(list)` `reverse(list)` `join(list, ", ")` | sort or flip a list, stick it together as text |
| `sum(list)` `average(list)` `biggest(list)` `smallest(list)` | maths on a list of numbers |
| `unique(list)` `shuffle(list)` | a list without repeats, mix a list up |
| `min(a, b)` `max(a, b)` `power(2, 10)` `ceiling(2.1)` | more maths |
| `upper(t)` `lower(t)` `trim(t)` `starts(t, "a")` `ends(t, "a")` | more text helpers |
| `find(x, "Sam")` | the place of something in a list or text, -1 if it isn't there |
| `seconds` | the clock in seconds, for timing and moving things |
| `json(x)` `dig(t, "player.name")` `dig_all(t, "players.name")` | make JSON, take one thing out of JSON, take a list out |
| `dig_number(t, "price")` | a number out of JSON, 0 if it isn't there |
| `read_things(cake, t)` `read_thing(cake, t)` | [JSON as a list of your own things](#json-as-your-own-things), or one of them |
| `fetch(url)` `send(url, x)` | read a web address, send something to one |
| `fetch(url, key)` `send(url, x, key)` | the same, with a secret key for servers that ask for one, like an AI model. Only in programs, never in a page |
| `request("PATCH", url, x, headers)` | <a id="request"></a>any way of asking (GET, POST, PUT, PATCH, DELETE), with your own headers: `dictionary("apikey", key)`. Use `""` when there's nothing to send |
| `mix(a, b, 0.5)` `clamp(x, 0, 100)` `fill(50, 0)` | halfway from a to b, keep x between 0 and 100, a list of 50 zeros |
| `args` `env("NAME")` `files("folder")` `exists("a.txt")` `command("dir")` | the computer (exe only, `exists` works everywhere) |
| `make_folder("photos/2026")` `is_folder(f)` `delete_folder(f)` `move_file(a, b)` `delete_file(f)` `file_age(f)` | folders and files. `delete_folder` only takes an empty folder, `move_file` never writes over another file, and `file_age` is in seconds |
| `try_command("git pull", give, folder, 60)` `command_worked` `command_mistake` | run another program and carry on when it fails. Everything after the command can be left out: what it reads, its folder, and how many seconds it gets |
| `try_request("GET", url, x, headers)` `answer_code` `answer_header("location")` | ask a server and carry on whatever it says. `answer_code` is 200, 404 and so on, and 0 when nobody answered |
| `ask_yes("Save it? ")` `quit(1)` | a yes or no question, and ending the program. `quit(1)` tells whatever started it that something went wrong |

If your program already uses one of the newer words (from `sum` down) as its own name, your name wins.

#### Easy words
These work everywhere. They're written in Lakerek themselves (`compiler/src/more.lak`), and a
program only carries the ones it uses. A name of your own always wins.

| word | what it gives back |
|---|---|
| `before("sam@home", "@")` `after("sam@home", "@")` | "sam", "home" |
| `inside("<b>hi</b>", "<b>", "</b>")` | "hi" |
| `words("the big race")` | a list of the words |
| `capital("hello")` `titlecase("the big race")` | "Hello", "The Big Race" |
| `plural(3, "apple")` | "3 apples" (knows mice, children, lives...) |
| `repeat("ha", 3)` `backwards("hello")` | "hahaha", "olleh" |
| `pad(7, 3)` `fit("Sam", 10)` `middle("Sam", 10)` | "007", exactly 10 letters wide, in the middle of 10 |
| `wrap(story, 40)` | the same text in lines of up to 40 letters. `newline` is a line break |
| `rupees(150000)` `dollars(19.5)` `pounds(5)` `euros(5)` | "₹1,50,000", "$19.50", "£5", "€5" |
| `commas(1234567)` `round(3.14159, 2)` | "1,234,567", 3.14 |
| `percent(45, 60)` | 75 |
| `iseven(4)` `isodd(5)` `isprime(7)` `sign(-4)` `factorial(5)` | true, true, true, -1, 120 |
| `binary(10)` `hex(255)` `frombinary("1010")` `fromhex("FF")` | "1010", "FF", 10, 255 |
| `chance(30)` `dice(6)` `coin` | true 30 times out of 100, 1 to 6, "heads" or "tails" |
| `distance(x, y, x2, y2)` `touching(x, y, r, x2, y2, r2)` | how far apart, are two circles touching |
| `approach(x, 100, 5)` `smooth(0.3)` | moves x up to 5 closer to 100, a gentle start and stop from 0 to 1 |
| `today` `timenow` | "2026-12-23", "14:05" on your own clock |
| `weekday(d)` `nicedate(d)` | "Wednesday", "23 December 2026" |
| `add_days(d, 7)` `days_between(today, "2027-01-01")` | another day, how many days |
| `yesno("Again?")` `menu("What now?", ["Play", "Quit"])` | asks until the answer makes sense |
| `say("hello")` | the computer says it out loud |
| `secret(12)` | 12 letters and digits nobody can guess, for passwords and codes |
| `hash(t)` | a fingerprint of some text (SHA-256). Not enough on its own to store passwords |

**There are about 1,100 more**, for maths, text, lists, dates, money, colours, science, games, music and changing units. See [WORDS.md](WORDS.md), or type `lakerek words money` to see the ones about money.

`every` does something again and again inside a loop, without stopping the rest of it:
```
loop
  every 2 seconds
    print("still here")
  end every
  wait 0.1
end loop
```

### Lists
```
names = list("Sam", "Alex")
add "Jo" to names
remove "Alex" from names
print(names)              # [Sam, Jo]
print(names 0)            # the first one: Sam
names 0 = "Samuel"        # change the first one
print(length(names))      # how many
if names has "Jo", print("Jo is here")
print(pick(names))        # a random one

loop names                # goes through each thing
  print(count, item)      # count = its place, item = the thing
end loop

scores = []               # an empty list, same as list()
add 10 to scores
```
Square brackets work too: `names = ["Sam", "Alex"]`, `names[0]`, `names[0] = "Bo"`, `split(line, ",")[1]`. The first one is number 0, like in
most other languages, and the last one is `names[-1]`.
A long list can go over many lines, with a comma after each thing. `names + ["Bo"]` makes a new, longer list.
A list holds one kind of thing (all numbers, or all text). `word 0` gives the
first letter of some text, and `word has "a"` checks inside text too.

### Lists of anything
Lists can hold lists, things and dictionaries, as deep as you like.
```
thing friend has name, score, bag
team = [friend("Sam", 4, ["map"]), friend("Asha", 9, [])]

add "rope" to team[0].bag          # change something deep inside
team[1].score += 5
loop p in team                     # name what the loop goes through
  print(p.name, length(p.bag))
end loop

board = grid(3, 3, "")             # 3 across, 3 down, all empty
board[1][2] = "X"                  # the second row, the third place
ages = dictionary(Sam = [4, 5])     # lists inside a dictionary
```
Words that look at a whole list. After the comma, `item` is each thing in turn:
```
good = only(team, item.score > 5)      # just the ones that fit
names = each(team, item.name)          # a new list made from this one
if every(team, item.score > 0), print("Everyone scored")
if some(team, item.name = "Sam"), print("Sam is here")
sam = first_where(team, item.name = "Sam")           # the first one that fits
sam = first_where(team, item.name = "Sam", nobody)   # or `nobody`, one of your own things, when none does
n = place_where(team, item.name = "Sam")             # its place in the list, -1 when none does
sort team by item.score down           # best first. Leave out  down  for smallest first
card = take(cards, 0)                  # takes the first one out of the list and gives it to you
insert(names, 0, "Jo")                 # puts it in front
mine = copy(team)                      # a list of its own, so changes don't touch the first
```
More small words: `tan(45)`, `code("A")` is 65, `letter(65)` is A, and colours are values
too: `tint = red`, `pick([red, blue])`, `circle x y 10 tint`.

### live: share it with everyone
Put `live` in front of a value and everyone who has the program open shares it. That's all
it takes to make a chat, a vote or a game for many players.
```
live votes = 0

page "Vote"
  text "Votes: {votes}" big
  text "People here: {people}"
  button "Vote", votes += 1
end page
```
```
lakerek run vote.lak      # opens it here. Open the link in a second tab to be two people
lakerek share vote.lak    # shows a QR code: phones and computers on your wifi can join
lakerek build vote.lak    # vote.exe runs on any Windows PC, and  vote.exe share  shares it (on Linux and Mac it's called vote)
```
- `live` goes in the main program, near the top. Lists, dictionaries and things can be live too.
- Everything else is each person's own, like the words they're typing.
- Two people clicking at the same moment both count. Nothing gets lost.
- `remove me from players when i leave` tidies up when someone closes the page.
- What's shared is saved next to the program (`vote.saved`), so it's still there tomorrow.
  Delete that file to start again.
- Save your `.lak` file and every open page gets the new version.
- With `run`, only this computer can open it. With `share`, anyone on your wifi who has the link
  can see and change what's shared, so only share it with people you trust.
- After a `wait`, others may have changed things, so check again before you use them.
- The values go to every page. Don't put secrets in a live value.

Try `examples/live_chat.lak` and `examples/live_game.lak`.

### saved: still there next time
Put `saved` in front of a value and it's still there the next time the program runs: a best score,
the settings, someone's cart. There's nothing to load and nothing to save.
```
saved best = 0
saved names = []

print("The best so far is {best}")
score = random(1, 100)
if score > best, best = score
```
- The value you write is only for the very first time. After that it starts with what it was when the program stopped.
- Numbers, text, true and false, lists, dictionaries and your own things can all be saved.
- `saved` goes in the main program, near the top. Change the value anywhere, without the word `saved`.
- An exe keeps them in a file beside it, like `my_game_saved.json`. Delete that file to start again.
  A page keeps them in the visitor's browser, and every page of a website shares the ones with the same name,
  so a `saved cart` on the shop page is there on the pay page too. A program online keeps them with its files.
- On a page that only reads a saved list, say what it holds: `saved cart = read_things(cart_line, "")`.
- When a thing gets a new part later, older saved ones get its ready-made value (`thing pet has name, fur or "brown"`), or start with it blank.
- Anyone can open that file or look in their own browser, so don't keep passwords or prices you rely on there.

Try `examples/rocks.lak`: a small game that remembers your best score.

### JSON as your own things
`json(cakes)` turns your things into text, for a file or a server. `read_things` turns that text back into them,
all at once, so there's no `dig` for every part.
```
thing cake has name or "", price or 5, sold or no

cakes = read_things(cake, load("cakes.txt"))
loop c in cakes, print("{c.name} costs {c.price}")

one = read_thing(cake, fetch("https://example.com/cakes/1"))
```
- Parts are matched by name. Anything else in the text is left out.
- A part that isn't there gets its ready-made value (`price or 5`). Without one it's 0, "", no or an empty list.
- `"40"` is fine for a number, and `"yes"` for a yes or no. Something that can't fit, like `"cheap"` for a price,
  stops with a mistake that says which one it was. Use `try` if the text comes from someone else.
- Empty text gives an empty list, so it works the first time, before the file is there.

### Level maps
Write a level as text, one letter for each square:
```
fixed cave = ["#######", "#P..o.#", "#######"]
draw_map(cave, 40, dictionary("#", "gray"))      # a square of 40 for each letter that has a colour
if map_hit(cave, x, y, 24, 24, 40, "#"), x = 0   # is this box touching a wall?
here = map_at(cave, x, y, 40)                    # the letter under a spot
start_at = map_places(cave, "P", 40)[0]          # where the P is: [across, down]
```
`map_change(level, x, y, 40, ".")` gives back the level with that square changed, like a coin that's gone.
`examples/treasure.lak` is a whole game made this way.

### Spreadsheets
```
save("orders.csv", csv(orders))                  # opens in Excel or Google Sheets. In a page: save_file("orders.csv", csv(orders))
goods = read_csv(cake, load("cakes.csv"))        # and back: a list of your own things
```
The top line of the spreadsheet has the names of the parts, in any order. Columns your thing doesn't have are left out, and
commas, semicolons and tabs all work. In Excel or Google Sheets, save or download it as CSV.
Text that a spreadsheet would run as a formula gets a `'` in front, because it may come from a stranger.

Moving an old saved list to `saved`:  `if length(cart) = 0, cart = read_things(cart_line, load("my cart"))`

### Save + load
```
save("best.txt", 120)
best = load("best.txt")     # gives back text ("" if the file isn't there yet)
```

### Colours + sounds
```
print(red("game over"))     # also green, yellow, blue, purple, cyan
clear                     # wipes the screen
beep
sound(440, 0.5)             # a 440 Hz note for half a second. The program waits for it
effect "coin"               # a short game sound, while the game goes on
```
The effects are boom, click, coin, hit, jump, laser, lose, pop and win.

### Game window
```
window 400 500                    # or: window 400 500 "My Game"

x = 200
loop
  circle 200 100 20 yellow        # across, down, size, colour
  box x 450 80 15 blue            # across, down, width, height, colour
  line 0 0 100 100 white          # from across, down to across, down, colour
  write 10 10 "score: 5" white    # across, down, the words, colour
  if pressed left, x = x - 8
  if pressed right, x = x + 8
end loop
```
- "Across" counts from the left edge, "down" counts from the top.
- Colours: red green blue yellow orange purple pink white black gray cyan brown.
- Keys: left right up down space enter escape shift, any letter, any digit.
- In a forever `loop`, the screen wipes and shows the new picture by itself each time round.
  Counting loops (`loop 40`) don't wipe, so you can draw lots of things at once.
- Without a forever loop, your picture just stays on screen. Closing the window ends the program.
- `mousex`, `mousey` and `click` read the mouse.
- `sparks x y orange` throws out a burst of dots that fly apart and go out by themselves. Write it once, when something blows up.
- `triangle 50 10 20 60 80 60 green` joins three corners. `camera_follow hero.x hero.y` keeps that spot in the middle of the window,
  for a world bigger than the window. Draw the score after `camera_off`.
- A game controller works by itself in a browser: the stick and the cross are the arrow keys (or W A S D), and the
  buttons are the other keys the game uses.
- <a id="games-on-a-phone"></a>On a phone or tablet, a game made with `lakerek web` gets buttons on the screen for the keys it uses,
  by itself: a pad for left, right, up and down (and one for W A S D), and a button for each other key.
  A tap on the picture is a click. The buttons go away when someone uses a keyboard.
  In a `bigscreen` game that uses `grab_mouse`, dragging looks around, a tap clicks, and keeping a finger still holds the
  button down. "use" is the right button, "next" is the wheel, and shift and ctrl stay down until the next tap.
  Where the game asks what was `typed`, "Aa" opens the phone's keyboard.

See `examples/game.lak` (a catch game), `examples/rocks.lak` (dodge the rocks, with a best score that stays), `examples/treasure.lak` (a cave to explore) and `examples/stars.lak` (a picture).

Colours: red green darkgreen blue sky yellow orange purple pink white black gray darkgray cyan brown sand,
or any colour code in quotes, like `box 0 0 20 20 "#8d5a34"`.

### 3D
```
window 800 480
turn = 0
loop
  box 0 0 800 480 sky           # the sky behind everything
  camera 0 2 -5 turn 0          # stand at across 0, up 2, back 5; turn left/right; look up/down
  cube 0 0 0 green              # a block at across 0, up 0, forward 0
  cube 1 0 0 "#8d5a34"
  if pressed left, turn = turn - 3
  if pressed right, turn = turn + 3
end loop
```
- `turn` is in degrees: 0 looks forward, 90 looks right. `look` goes from -89 (down) to 89 (up).
- Blocks far away fade into the sky colour. Blocks hidden behind other blocks are skipped for you.
- Shapes drawn after the cubes (like a score) go on top of the 3D picture.

More shapes, at any size and place. In a browser page your graphics card draws them (WebGL),
so thousands are fine. In an exe the processor draws the same picture, so keep it smaller there.
```
window 800 480
loop
  t = seconds
  camera 0 3 -7 0 -20
  light 4 8 -4                  # a lamp at this place
  fog 25 60                     # starts to fade at 25 away, gone at 60
  block 0 -1.6 0 9 0.2 9 gray   # across, up, forward, then width, height, depth
  spin t * 60, 25               # turn and tilt the shapes after this line
  block -2 0 0 1 1 1 orange
  spin 0 0
  ball 0 0 0 1 red              # across, up, forward, size
  cone 2 0 0 0.7 2 green        # across, up, forward, size, height
  tube 0 0 -2 0.4 1 yellow
end loop
```
The size of a ball, cone or tube is from its middle to its edge. See `examples/shapes3d.lak`.

### Big browser games
These need a browser (`lakerek run` opens one, `lakerek web` makes the page). They're for games
that fill the whole screen, or make their own 3D, pictures and sounds. `projects/emberwild` uses all of them.

| word | what it does |
|---|---|
| `bigscreen "My game"` `screenwide` `screentall` | a window as big as the page, and its size right now |
| `tapped space` `typed` `wheel` | pressed just now (once, not held), letters typed, mouse wheel |
| `frametime` | seconds since the last picture. Multiply speeds by it and things move the same on every screen |
| `grab_mouse` `free_mouse` `movedx` `movedy` | hide the mouse and look around with it |
| `wipe` `see_through 0.5` `roundbox x y w h r red` | clear the picture, see-through drawing, a box with round corners |
| `letter_size 24` `letters_from "middle"` `textwide(t)` | how writing looks, and how wide it is |
| `sprite(pixels, 16, 16)` `stamp(picture, x, y, w, h)` | make a picture from numbers, draw it |
| `image "ship.png" x y 64 64` | a picture from a file next to your program: across, down, width, height. `lakerek web` puts it inside the page |
| `image_turned "ship.png" x y 64 64 45` | the same, turned by 45 degrees |
| `image_frame "walk.png" 3 8 x y 64 64` | the 3rd of 8 pictures standing side by side in one file. Count up slowly and it walks |
| `music "happy"` | plays softly again and again while the game goes on: happy, calm, danger, night or race, your own notes (`music "C4 E4 G4 -"`), or a file (`music "song.mp3" 0.5`). `music ""` stops it |
| `play_file "boom.mp3" 0.5` | a sound from a file, half as loud. The game doesn't wait |
| `if game_button(220, 200, 200, 50, "Play"), start_game` | draws a button, and is yes the moment it's clicked. A colour can go at the end |
| `if every_seconds(2), add_bat` | yes once every 2 seconds |
| `shake 8` | the picture shakes for a moment, and a phone or controller that can shakes too |
| `float_text x y "+10" "yellow"` | words that rise and fade by themselves |
| `make_sound(wave)` `play(boom)` | make a sound from numbers, play it |
| `gpu_shader` `gpu_mesh` `gpu_draw` and the other `gpu_` words | your own 3D on the graphics card (WebGL) |

`import "engine3d"` gives you a ready 3D engine on top of those: camera, sky, sun shadows, water, boxes and noise.
Long text over many lines goes between `"""` and `"""`.

### Web APIs
```
thing player has name, health
players = [player("Sam", 100)]

# Says hello to someone
when get "/hello/{name}"
  return "Hello {name}!"
end when

when get "/players"
  return players                      # things and lists turn into JSON
end when

when post "/players" player p         # reads a player out of the JSON that was sent
  if p.name = "", refuse 400 "A player needs a name"
  add p to players
  return p
end when

when get "/add" number a, number b    # /add?a=2&b=3
  return a + b
end when

serve 8080
```
- Open http://localhost:8080/docs to see and try every route. The `#` comment above a route
  is its description. `/openapi.json` is there for other tools.
- Inputs are checked for you: a missing or wrong one gets a clear message, and your code never sees it.
- `refuse 404 "Not here"` says no. `header("Name")` reads a header. `return html("<b>hi</b>")` sends a page.
- `share "site"` gives out the files in a folder. Hidden files, names that start with `_`, `.lak` files, `secrets.txt` files
  and paths outside it are refused. Give visitors' files a folder of their own, so nothing your program saves is in it.
- `visit("/hello/Sam")` asks your own API without starting it, so you can use it in a `test`.
- `needs` lines from `import "proof"` work in routes too: `needs amount > 0`.
- A mistake in one route answers "problem" and the server keeps going.
- `serve 8080` only answers your own computer. `serve 8080, everyone` answers your network too, so add your own login check first.
- Requests that change something run one at a time, so two of them can't change a list at the same moment. One that's waiting for the
  internet (`fetch`, `send`, `send_email`, `human`) lets the next one in, so a slow answer doesn't hold up your other visitors.
  Requests that only look things up run beside each other, on every core. Lakerek works out which is which.
- Ctrl+C stops the server safely: the visitors who are inside get their answer first.
- A real database, signing in with a company account, health, numbers and logs are in [servers](docs-servers.md).

#### Logins and safety
| word | what it does |
|---|---|
| `lock(password)` | turns a password into text that's safe to save. It can't be turned back |
| `unlocks(password, locked)` | true when it's the right password |
| `stretch(password, email)` | in a page: does the slow work on the visitor's own device, so you never send the password itself. Keep `seal(it, secret)` on the server |
| `give_cookie "visit", ticket, 30` | the visitor's browser remembers this for 30 days. 0 days forgets it |
| `cookie("visit")` | reads it back. It's empty if there isn't one |
| `limit 5, 60` | at most 5 tries in 60 seconds from one visitor. Add a third part to count something else, like an email |
| `seal(message, secret)` | a mark that only someone with the secret can make |
| `sealed(message, secret, mark)` | true when the mark is real and the message wasn't changed |

```
when post "/login" text name, text password
  limit 5, 60
  if not unlocks(password, load("password.txt")), refuse 401 "That's not right."
  give_cookie "visit", seal(name, my_secret), 30
  return "Hello {name}!"
end when
```
Pages can't read these cookies, and other sites can't use them.

See `examples/api.lak` and `tests/server_words.lak`.

### Pages
```
clicks = 0
who = ""

page "Clicker"
  title "Clicker"
  input who "Your name"
  text "{who} clicked {clicks} times" big
  row
    button "Click me", clicks += 1
    button "Start again" red
      clicks = 0
    end button
  end row
end page
```
There's nothing to update by hand: when a variable changes, the page redraws the parts that are different.
`lakerek run` makes the page and opens it in your browser. `lakerek web` only makes it.

| line | what it shows |
|---|---|
| `title "Hi"` `text "Score: {score}"` | words. Put a colour, `big`, `small`, `bold` or `center` at the end |
| `button "Add", score += 1` | a button. Use more lines and `end button` to do more |
| `input name "Your name"` | a box to type in. It changes `name`. If the variable holds a number, it only takes numbers |
| `checkbox done "Finished"` | changes `done` between true and false |
| `slider size 1 100 "Size"` | changes `size` |
| `choose colour ["red", "blue"] "Colour"` | pick one thing from a list |
| `picture "cat.jpg" "A sleepy cat"` | a picture, with words for people who can't see it |
| `link "Lakerek" "https://example.com"` | a link |
| `chart sales months "Sales"` | a bar for each number. The names and the title can be left out, and `chart ages` draws a whole dictionary |
| `textbox message "Your message"` | a bigger box, for many lines |
| `date day "Which day?"` | pick a day. `day` becomes text like `"2027-01-02"` |
| `photo pic "Add a photo"` | pick a picture, or take one on a phone. `picture pic "Your photo"` shows it, and `send` can send it |
| `popup show_cart "Your cart"` ... `end popup` | a window over the page, open while `show_cart` is yes. Its cross, Escape and a click beside it close it |
| `stars 4.5 "12 reviews"` | stars out of 5 |
| `rate score "How was it?"` | five stars to press. `score` becomes 1 to 5 |
| `slides ["mug.jpg", "boat.jpg"] "Things we made"` | pictures to swipe through, with arrows |
| `video "making.mp4" "How we make a mug"` | a video with its own play button |
| `countdown "2027-01-01" "The sale ends in"` | how long until that day, ticking. `"2027-01-01 18:00"` gives it a time too |
| `fold "How long does it take?"` ... `end fold` | a question that opens to show what's inside |
| `share_it "Look at this mug!"` | a phone's share menu, with this page's link. Elsewhere it copies them |
| `print_page` | print the page, without its buttons |
| `table orders "ref total"` | <a id="tables"></a>a table with a row for each thing. Leave out the names to show every part. A click on a heading sorts by it. Lists of lists and dictionaries work too |
| `notice "Added to your cart"` | a short message at the bottom that goes away by itself. `notice("Sold out", "red")` gives it a colour |
| `progress score 100 "Next level"` | how far along something is |
| `input pass "Password" hidden` | a box that shows dots |
| `tabs where ["Shop", "Cart"]` | buttons to switch between parts of the page. On a phone they sit at the bottom. It changes `where` |
| `grid` ... `end grid` | as many side by side as fit |
| `model "boat.glb" "A little boat" orange` | a 3D model you can turn with a finger, the mouse or the arrow keys. The colour can be left out. A list of numbers works too, 9 for each triangle |
| `theme "dark" orange` | dark, light or auto, and the colour of the buttons. [More themes](#ready-looks) |
| `app "My shop" "icon.png"` | people can put the page on their home screen, and it still opens without internet |
| `row` `column` `card` ... `end` | side by side, underneath each other, in a box. `gap` leaves some space |

The boxes can change a part of something too: `checkbox job.done "Done"`, `input player.name "Name"`,
`slider prices["boat"] 1 100 "Price"`. In a loop over a list, each one changes its own.

`if` and `loop` work inside a page, and a function that uses these lines is your own page part.
`fetch` and `send` work too, so a page can talk to your API: `share` the page's folder from the
same server and use addresses like `fetch("/players")`.
See `examples/easy_words.lak`, `examples/click_page.lak`, `examples/todo_page.lak` and `examples/little_shop.lak`: a shop with a cart
and orders on WhatsApp. `lakerek new myshop shop` starts you with your own copy.

### <a id="ready-looks"></a>Ready-made looks and movements
Write them at the end of a line, as many as you like. You need no CSS for any of this.

```
theme "dark" "#ff6b00"

page "My shop"
  menu "My shop"
    link "What we make" "#What we make"
    button "Get a quote" goes to "/quote.html"
  end menu

  hero center dots
    title "Your idea, printed for real" letters
    text "Send a photo, a sketch or just a sentence." soft appear
    button "Shop now" goes to "/shop.html" big glow
  end hero

  section "What we make"
    grid 3
      card lift glow appear
        title "Desk gear"
        text "from ₹199" bold main
      end card
      card lift glow appear
        title "Gifts"
        text "from ₹149" bold main
      end card
    end grid
  end section

  footer
    text "Made in India"
  end footer
end page
```

| parts | what they are |
|---|---|
| `menu "My shop"` ... `end menu` | the menu at the top. On a phone it folds away behind a button |
| `hero` ... `end hero` | the big part at the top |
| `section "What we make"` ... `end section` | a part of the page with its own heading. A link to `"#What we make"` goes there |
| `footer` ... `end footer` | the bottom of the page |
| `grid 3` ... `end grid` | 3 side by side, and fewer on a small screen |
| `button "Shop" goes to "/shop.html"` | a button that opens another page |

| looks | |
|---|---|
| words | `big` `huge` `small` `bold` `soft` `main` `badge` `center` |
| boxes | `glow` `shadow` `glass` `outline` `round` `plain` `wide`, and `dots` or `lines` behind it. `glow blue` picks the colour |
| under the mouse | `lift` `grow` `tilt` `shine` |
| when you reach it | `appear` `from_left` `from_right` `zoom_in` `blur_in` `letters` |
| all the time | `float` `pulse` `sway` `spin` |

Nothing moves for people who asked their computer for less movement.

Themes: `dark` `light` `auto` `midnight` `charcoal` `ocean` `forest` `paper` `candy` `lavender`. After the theme you can
put the main colour, and then the colour of the page: `theme "dark" "#ff6b00" "#08080c"`.

To change all the cards at once, or all the buttons, use a `look` with their name:

```
look card
  round corners 18
  glow orange when hovered
end look

look button, lift when hovered

page "My shop"
  card
    text "Hello"
  end card
end page
```

| in a `look` | |
|---|---|
| `glow orange` `soft shadow` `glass` `round corners 18` | how it looks |
| `lift` `grow` `shrink` `tilt` | moves it a little |
| `side by side` `stacked` `3 across` `centered` `in the middle` | where things go. A number after the first three is the space between |
| `appear` `appear from left` `zoom in` `blur in` `float` `pulse` `sway` `spin` | movements. `float for 3 seconds` sets how long one takes, `appear when seen` waits until you get there |
| `... when hovered` `... when pressed` `... when chosen` | any line at all, only then: `background orange when hovered` |

See `examples/easy_site.lak` for a whole page, and `examples/all_looks.lak` for every look.

### Websites
`lakerek run folder` opens the whole website on your own computer, and the page changes each time you save.
Nobody else can see it. Pages that ask a server of yours need that server's own way of running.

`lakerek web folder` makes a whole website: every `.lak` file in the folder becomes a page in `folder/ready`, already
filled in, so Google and people with slow phones see the words straight away. Add `--from http://localhost:8080` to fill
the pages in with what your own server says.

```
style "look.lak"
menu_open = no
email = ""

page "Cubes"
  tag "header.top"
    tag "a[href=/]" "Cubes"
    tag "button.menu"
      set "aria-expanded" menu_open
      on "click", menu_open = not menu_open
    end tag
  end tag
  tag "h1.big" "We make **cubes**"
  tag "p" "Read [how it works](/how.html)."
  tag "strong[counts]" "1200"
  field email "input.wide[type=email]" "you@example.com"
end page
```

| word | what it does |
|---|---|
| `tag "h2.big#top[lang=en]" "words"` | any piece of a page. `**bold**` and `[words](/address)` work in its words. A block ends with `end tag` |
| `set "name" value` `on "click", ...` | inside a tag: one of its settings, and what happens |
| `field name "input.wide"` | a box, tick or list that changes a variable |
| `style "look.lak"` `head '<meta ...>'` `drawing "icons/cart.svg"` | [how the page looks](#looks), from a file (a `.css` file works too), a line for the top of the page, a drawing you can colour |
| `[seen=class]` `[scrolled=class]` `[scrolled=class down]` `[counts]` | add a class when it's seen, or after scrolling, or while scrolling down. Count a number up |
| `reveal("h2, .card", "rise")` | adds a class to each one as it comes on screen |
| `come_in("h2", "rise, blur")` `lean(".big")` `tilt(".photo")` `press_rings("button")` | pieces come in with a movement, lean or turn towards the mouse, and a soft ring where you press |
| `page_progress(".bar")` `soft_wheel` `scroll_move(".card", "img", "move 0 -6% to 0 6%", "top 100%", "bottom 0%")` | a bar that grows as you go down, a gliding mouse wheel, and something that moves along with the page |
| `has_mouse` `no_tracking` `this_page` `this_site` `world_time` `hash_parts` `hide_hash` | what the browser knows: a mouse or a touch screen, a visitor who asks not to be followed, the address, the time, and what's after the `#` |
| `browser_save("colour", "red")` `browser_load("colour")` `browser_forget("colour")` `tab_save("step", "2")` | keep something in the visitor's browser, or only until this tab closes |
| `mark_page("mood", "calm")` `share_link("My mug", address)` `on "saved_elsewhere cart", ...` | put `data-mood` on the page for your style sheet, open the phone's share window, and notice a change made in another tab |
| `address_part("id")` `go_to("/cart.html")` `for_address(t)` | reads `?id=5`, opens another page, makes text safe for an address |
| `scroll_to("#prices")` `scroll_down("#messages")` `focus_on("#name")` `copy_text(t)` | small page helpers |
| `on_phone` `online` | true or false |
| `can_install` `install_it` | "button", "share" (iPhone) or "". With a `manifest.json` in the folder the site also opens without internet |
| `save_file(name, t)` `file_size(f)` `file_url(f)` `photo_small(f, 800)` | downloads and chosen files |
| `read_shape(f)` `measure_shape(s)` `save_stl(name, s)` `model s "words" orange yes` | 3D files. Add `wires` to draw only the lines |
| `qr("https://...")` `robot_check token "site key"` | a QR code, and Cloudflare's "are you human" box (`human(token)` checks it on the server) |
| `analytics("G-123", said_yes)` `track("add_to_cart")` | Google Analytics, only after a yes |

A `_headers` or `_redirects` file in the folder is used online. `{code in /page.html}` in `_headers` becomes the
fingerprints of that page's scripts, for a strict safety rule.

### Looks
A `look` says how a part of the page looks. Write it in the page, or in a file of its own with `style "look.lak"` in the page.

```
ink = #222
orange = #ff6b00

look "h1"
  text size 40
  text color {orange}
end look

look ".card"
  background white
  text color {ink}
  padding 12 20
  round 8
  shadow 0 2 10 rgba(0, 0, 0, .2)
  look "&:hover", background {orange}
  look "img", width 100%
end look

when screen up to 600
  look ".card", padding 8
end when

movement appear
  at 0, opacity 0
  at 100, opacity 1
end movement
```

- After `look` comes which parts: `"h1"` every heading, `".card"` everything with that class, `"#menu"` the one with that name.
  A look inside a look is for what's inside it, and `&` is the outer one itself.
- Each line is what to change and its value. Every CSS word works, with spaces in place of the `-`: `border radius 8`. The ones you
  use most have a short name: `text color`, `text size`, `text weight`, `round`, `shadow` and `layer`.
- A plain number is a number of dots on the screen. `50%`, `2em` and `100vh` work too. `important` at the end wins from other looks.
- `orange = #ff6b00` gives a value a name, and `{orange}` uses it.
- `when` can be: `screen up to 600`, `screen from 900`, `screen 600 to 900`, `less motion`, `touch`, `mouse`, `dark`, `printing`, and more of them with `and`.
- `lakerek convert style.css` turns a CSS file into looks, and keeps its comments.

### Put it online
A server program can run on Cloudflare for free, so your computer can be off:

```
lakerek cloud server.lak            try it on this computer first
lakerek publish server.lak          put it online (asks before the first time)
lakerek secret server.lak EMAIL_PASS   give it a password that only it can read
```

Files you `save` are kept online too. `share "photos", "/photos", "*.zip, notes.txt"` gives out a folder, and never the
files named at the end. `send_email to subject words` sends email through your own account.
<!-- /Websites -->

### Pages in one place, server in another
Some hosts only have files, like Firebase and GitHub Pages. This puts everything your program shares in a folder for them,
and tells the pages where the server is:

```
lakerek files server.lak web-files --server https://my-shop.me.workers.dev
```

In the pages, `server_address` is that address, or `""` when they're together. So write
`fetch(server_address + "/players")` and it works both ways. The folder has a `firebase.json` with the rules from your
`_headers` and `_redirects`. Add `--hidden` to keep a test copy out of search engines. Cookies don't travel between two
addresses, so send a login along yourself: `request("GET", server_address + "/me", "", dictionary("Authorization", "Bearer " + pass))`.
<!-- /Websites -->

### Web server
For full control, answer every visitor yourself:
```
listen(8080)
loop
  page = visitor                  # waits for someone to open a page
  if page = "/"
    reply("<h1>hello!</h1>")
  else if page = "/hi" and method = "POST"
    reply("hi " + safe(posted("name")))
  else
    reply_file("site" + page)       # sends a file; paths with .. are refused
  end if
end loop
```
- `posted("name")` reads a form field, a JSON field, or `?name=` from the address.
- `reply` works out if it's HTML, JSON or plain text. A visitor that gets no reply gets "not found".
- The server only listens on your own computer (localhost).

## Projects
In `projects/`:
- `star_patrol.lak`: space shooter. Arrows to move, space to shoot, enter to play again.
- `cubiland.lak`: a 3D block world. W A S D walk, arrows look, space jump, left click dig, right click place, 1 to 6 pick a block, P save.
- `emberwild/`: a big 3D block world to dig, build, farm and survive in, with its own engine, creatures, sounds and
  worlds that go on forever. `lakerek run projects/emberwild/emberwild.lak`. No Rust yet? Download `emberwild.html` and open it.
  To share a world, run its server: `lakerek run projects/emberwild/server.lak`, then open http://localhost:4871.
  That only answers your own computer. Add `"Our world" friends` at the end to let others on your Wi-Fi join with a code.

### Ideas from other languages
Handy things people like in Python, JavaScript, Rust, Java, Kotlin, Go, Ruby, C and C++, in plain words.

```
# an input with a ready-made value, and inputs by name
function greet person, times or 2 =
  loop times, print("hi " + person)
end function
greet("Sam")
greet("Sam", times = 5)

# more than one value at once
a, b = 1, 2
a, b = b, a
first, last = split("Sam Lee", " ")
function low_high nums =
  return smallest(nums), biggest(nums)
end function

# a thing built on another thing. The old one is still there as  me.monster_shout
thing monster has name, health or 10
thing boss is a monster has rage or 5
function monster.shout = return me.name + "!"
function boss.shout = return me.monster_shout + "!!"

# a fixed set of words. `check` tells you if you forgot one
choices mood has happy, sad, angry
today_i_am = mood.happy
check today_i_am
  is mood.happy, print(":)")
  is mood.sad or mood.angry, print(":(")
end check

# collects a list to give back
function evens n =
  loop n
    if count % 2 = 0, give count
  end loop
end function

# keeps its answers, so asking again is instant
remember function fib n =
  if n < 2, return n
  return fib(n - 1) + fib(n - 2)
end function
print(fib(80))
```

| write | what it does |
|---|---|
| `age = number(answer) or else 0` | uses the second one if the first one fails |
| `try 3 times` ... `if it fails` ... `end try` | tries again before giving up |
| `must money > 0, "you need money"` | stops with your message if it isn't true. `fail("oh no")` always stops |
| `at the end, print("bye")` | runs when the function finishes, however it finishes |
| `unless tired, print("run")` | the opposite of `if`. It can also be a block with `end unless` |
| `lives--` `score++` | one less, one more |
| `loop 10 down` | `count` goes 9, 8, 7 ... 0 |
| `loop food, price in prices` | the key and the value of a dictionary. On a list: the place and the thing |
| `is 1 to 9` `is over 90` `is under 0` | in a `check` |
| `if 3 in nums` `if x not in nums` `if 0 < x < 10` | checks |
| `names[-1]` `names[1 to 3]` `names[2 to end]` | the last one, places 1, 2 and 3, and everything from place 2. Works on text too |
| `names.sorted().first()` `"  sam ".trim().upper()` | any word can go after a dot |
| `"{price:2}"` `"{n:,}"` `"{share:%}"` `"{name:>10}"` `"{n:03}"` | 2.50, 1,234,567, 45%, lined up on the right, 007 |
| `"ha" * 3` `2 ** 10` `7 // 2` | "hahaha", 1024, 3 |
| `0xff` `0b101` `1.5e3` | 255, 5, 1500 |
| `if changed(score), beep` | true only when it's different from last time |
| `seed 5` | makes `random` give the same numbers every time |
| `function spot.plus other =` | makes `a + b` work for your thing. Also `minus` `times` `over` `same` `less` |
| `function spot.text =` | the words `print` shows for your thing |

Stacks, queues, patterns, bytes and pipes are words: `pop(list)`, `pop_first(list)`, `pop_biggest(list)`,
`put_sorted list, x`, `fits(plate, "@@##@@####")` (`@` a letter, `#` a digit, `?` anything, `*` any amount),
`find_pattern(text, "####")`, `read_bytes(file)`, `pipe_put "jobs", x` and `pipe_take("jobs")` between jobs made with `start`.

### C, C++, Rust and JavaScript files
Put the file next to your program and import it. Its functions work like your own:

```c
// fast.c
int add_up(const int *nums, int how_many) {
  int total = 0;
  for (int i = 0; i < how_many; i++) total += nums[i];
  return total;
}
```
```lakerek
import "fast.c"
print(add_up([1, 2, 3]))
```

- **C and C++** (`.c` `.cpp`): numbers, `bool`, `char*`, `std::string`, `std::vector` of numbers, and a list written as
  `double *nums, int how_many`. A list that isn't `const` comes back changed. You need a C compiler: gcc, clang, zig or
  Visual Studio Build Tools. Lakerek finds it by itself. The finished `.exe` has the C part packed inside.
- **Rust** (`.rs`): every `pub fn` with numbers, `bool`, `&str`, `String` and `Vec`. Nothing extra to install.
- **JavaScript** (`.js`), on pages: every `function`, or only the `export function` ones when there are any. Say what it gives back in the note above it: `/** @returns {number} */`.
- **Python**: `import numpy as np`, see below.
- **A .dll** that's already on the computer: `call_library("user32.dll", "GetSystemMetrics", 0)`. Whole numbers and text only.

C can do anything to your program's memory, so a mistake there can close the program without a message.
<!-- /Ideas from other languages -->

### Python libraries
```
import math
import random
import numpy as np

print(math.sqrt(2))
dice = random.randint(1, 6)
numbers = np.arange(1, 11)
print(numbers.mean())
print("lakerek".upper())
```
Any Python library works. Python only loads in programs that use `import`, so other
programs stay small and fast. If a library isn't installed yet, `lakerek run` asks
"Install it now? (y/n)" and runs `pip install` for you. `import random` replaces
Lakerek's own `random(1, 10)` in that file.

### Text with names in it
Put any value in `{ }` inside "double quotes" (like JavaScript):
```
print("{name} scored {score} points, double is {score * 2}")
```
Text in 'single quotes' stays exactly as it is, so JSON like `'{"ok": true}'` is safe.

### Dictionaries
Like Python: look things up by a text key.
```
ages = dictionary(Sam = 16, Alex = 15)     # a name with a space needs quotes: "ice cream" = 90
ages "Jo" = 17                 # add or change
print(ages "Sam")              # 16
if ages has "Jo", print("yes")
remove "Alex" from ages
loop ages                      # item is each key
  print(item, ages item)
end loop
print(length(ages), keys(ages))
```

### Things (objects)
Like Java: a thing groups values together. Things are shared, so changing a part
changes it everywhere.
```
thing player has name, health
hero = player("Sam", 100)
hero.health = hero.health - 25
print(hero.name, hero.health)
print(hero)                    # player(name: Sam, health: 75)

function player.heal amount =  # a function inside a thing: `me` is the thing
  me.health = me.health + amount
end function
hero.heal 10
team = list(hero, player("Alex", 80))
loop team
  print(item.name)
end loop
```

### check / is / otherwise
Like Rust's `match`:
```
check day
is 1, print("monday")
is 6 or 7
  print("weekend")
otherwise
  print("a weekday")
end check
```

### fixed
Like Rust: a fixed value can never change. `fixed speed = 5`, then `speed = 6` is a mistake.

### try / if it fails
Like Java and Python: a mistake inside `try` jumps to `if it fails` instead of stopping
the program. `problem` holds what went wrong.
```
try
  age = number(ask("age? "))
if it fails
  print("that wasn't a number:", problem)
end try
```

### Bigger programs: more than one file
```
import "monsters.lak"          # quotes = your own Lakerek file, next to this one
```
Its functions, things and values can be used straight away. Mistakes inside it
are shown with its name and line number. Each file is only added once.

### Tests
```
test "doubling works"
  expect double(4) = 8
  expect names = list("Sam", "Jo")     # lists can be compared with = too
end test
```
`lakerek test file.lak` runs every test block (and not the rest of the program), then says
which passed. A failed `expect` shows what it got and what it expected:
`line 9: got 6, expected 7`. A problem inside a test fails that test, and the others still run.
`lakerek run` skips test blocks. Lakerek's own tests are in `tests/core.lak`.

### Using every core: together
```
results = together(slow_prime, numbers)
```
Runs `slow_prime` on every item of the list, spread over all the computer's cores, and
gives back the list of answers in the same order. The function takes one input (a number
or text) and gives back a number, text or true/false. It can only use its own variables,
not shared ones, because they run at the same moment (Lakerek checks this and tells you).
In a browser page `together` works too, one item after another.

Many loops don't need it any more: when no round needs anything from another round, Lakerek
[shares the loop out by itself](docs-speed.md#loops-on-every-core).

### When there's a problem
A problem while running shows the line, what went wrong, what to do, and how it got there:
```
Problem while running, line 1
    1 | function half n = 10 / n
  You can't divide by zero.
  How it got there:
    line 3   | print(half(x))
    line 6   | show_all 0
```

### For work: what companies ask for
`lakerek new invoices company` starts you with a small working API that uses all of this. It's also in `examples/invoices.lak`.

**Say what kind each input is**, and it's checked before the program ever runs, even in a function nobody has called yet:
```
thing order has id as number or 0, customer as text, total as number, paid as yes/no or no

function with_tax price as number, rate as number or 18 gives number =
  return round(price + rate% of price, 2)
end function
```
Kinds are `number`, `text`, `yes/no`, `list of number`, `dictionary of text`, the name of a thing, or the name of your `choices`. You can leave them out, as always.

**When the answer may be nothing**, say so, and Lakerek finds every place that forgot to check before the program runs:
```
function find_user name as text gives user or nothing =
...
u = find_user("Zed")
print(u.age)                    # a mistake: `u` may be nothing here
if u is not nothing, print(u.age)      # fine
```

**Interfaces** say what different things have in common, so one list can hold all of them:
```
interface payable has total as number, can pay amount as number gives text

thing invoice is payable has total as number
function invoice.pay amount as number gives text = "paid {amount} of {me.total}"
```

**A database.** SQLite, in one file, with a table made for you from each thing. For PostgreSQL, write
`open_database "postgres://sam:secret@db.example.com/shop"`: the rest stays the same. [More](docs-servers.md#a-database)
```
open_database "shop.db"
db_add(order(0, "Sam", 250))                               # gives its number back
big = db_read(order, "where total > ? order by id", 100)    # a list of orders
all or nothing                                             # if any line in here fails, none of it happened
  db_change(big[0])
  db_run("update stock set left = left - 1 where name = ?", "mug")
end all
```
Values go in with a `?`. Joining them into the words with `+` or `{ }` is refused, because that's how databases get broken into.
There's also `db_remove`, `db_number` and `db_text`. In a test, every test gets an empty database, never your real one.

**Exact money.** `exact decimals` at the top makes `0.1 + 0.2 = 0.3` true, the way a spreadsheet does, to 15 digits.

**Kinds of problems.** `fail("no order 7", "missing")` can be told apart later with `problem_kind`. In a web API the visitor
gets the right answer number: `missing` is 404, `not allowed` 403, `not signed in` 401, `taken` 409, `bad` anything 400, or give a number yourself.
`if it fails "missing"` catches only that kind. Write one for each kind you expect, and a plain `if it fails` last for the rest.
A kind nobody catches goes on to whoever called the function. `always` before `end try` starts a part that runs whether it worked or not.

**A log.** `log "order 7 is paid"`, `log_warning(...)` and `log_problem(...)` write one line each with the date and time.
`log_to("shop.log")` keeps them in a file too, and starts a new one when it's full (5 MB, the last five are kept).

**Settings outside the program.** `setting("PORT", "8080")` looks in the computer's settings, then in `settings.txt` and
`*.secrets.txt` beside the program (lines like `PORT = 9000`), then uses `"8080"`. Without a second part it stops and says what's missing.

**Only this file can use it.** `private` in front of a function, thing or value keeps it inside its own file. In front of a part of a thing,
like `thing account has owner as text, private balance as number or 0`, only that thing's own functions can read or change it.

**Signing in, clouds, tests with stand-ins.** [Servers](docs-servers.md), [clouds](docs-clouds.md) and [tests and safety](docs-tests-and-safety.md)
have the words for them. Thinking about using Lakerek in a company? Read [Lakerek at work](docs-companies.md) first: it also says what's missing.

**Use Lakerek code from other languages.** `lakerek library prices.lak` makes a folder with everything C, C++, C#, Rust, Go, Java (22 or newer),
JavaScript, TypeScript and Python need to call your functions. [How to use it](docs-moving-to-lakerek.md).

**For the build server.** `lakerek test file.lak --report results.xml` writes the results the way Java's JUnit does, which most of them read.
`lakerek docs file.lak` makes a page from the `#` notes above your functions.

**The same packages every time.** `lakerek get name@v1.2` takes one version and writes its fingerprint in `packages/lock.txt`.
`lakerek get check` says if anything changed since.

### Packages
`import "name"` looks in three places, in order:
1. `name.lak` next to your file
2. `packages/name/name.lak` (or `main.lak`), in your folder or a folder above it
3. the packages that come with Lakerek: **maths** (clamp, average, biggest, is_prime...),
   **game** (touching, inside, wrap, chance...), **words** (count_words, backwards, stars...)

Find packages with `lakerek search word` (it looks in `packages/index.txt`). Get one by its name with `lakerek get name`,
or straight from a link: `lakerek get https://github.com/someone/thing` (needs git)
or from a folder: `lakerek get ../my_tools`. It goes in `packages/` and is written down in
`packages/list.txt`, so `lakerek get` on its own gets them all again on another computer.
A package is just a folder with a `.lak` file in it. Its first `#` line is its description.
Only the functions you use are put in your program.

### Doing things at the same time
```
start cook "rice", 3      # cook runs in the background
start cook "soup", 1
print("cooking...")        # this runs straight away
wait for all               # wait until every started function is done
```
`start` works with your own functions. They share the same variables. Like Python, one runs
at a time, and they take turns: whenever one waits (`wait`, `ask`, `visitor`) and every few
milliseconds. So a server can deal with a slow job while the rest keeps going. A program
waits for its started functions before it ends. Draw on the game window from the main
program only. `start` can't be used with Python `import` in an exe yet (in a web page it can).

### Editor help (VS Code)
Install `vscode/lakerek.vsix`. Then as you type you get:
- suggestions for your functions, things, variables, built-in words and ready-made blocks
  (type `loop` and press Tab); after `hero.` it lists the parts and functions of a player
- hover over a name to see what kind of value it holds, its inputs and the `#` comment above it
- F12 (go to definition) jumps to where a function, thing or variable is made, even in another file
- the Outline panel lists everything in the file
- F2 renames a name everywhere it's used, even in other files you import. It knows the
  difference: renaming a function's own variable only changes it inside that function, and
  renaming a part (`hero.health`) only changes it on that kind of thing. Text and comments
  are left alone, except names inside `{ }` in text.
- Format Document (Shift+Alt+F) tidies the file: indenting, spaces after commas and around
  `=`. It never changes what the program does. Turn on "Format On Save" in Settings to do it
  every time you save. The same tidying is `lakerek format file.lak`.
- mistakes in red, with one-click fixes. They show after the end of the line, 5 seconds after you left it, or when you save
- a colour for each kind of function: showing, asking, changing, making, working out, files and drawing. Your own names stay plain
- **New Lakerek file** under File > New File
- what goes into a function while you write it, and Shift+F12 shows every place a name is used
- F5 runs the program and stops at your breakpoints. No setup needed

Other editors (Cursor, Neovim, Helix, JetBrains) get the same help: see `docs-editors.md`.

### Debugging
- Put `pause` on any line: the program stops there and shows every variable.
- `lakerek debug game.lak` stops before every line. Enter = next line,
  `v` = show variables, `c` = keep running, `q` = stop.
- In a browser page, `pause` shows the variables and a Continue button.
- In your code editor, click left of a line number and press F5: the program stops there.

### Mac and Linux
Everything works there too. One line puts Lakerek in `~/.lakerek`, with everything it needs:
```
curl -fsSL https://raw.githubusercontent.com/Itihaas-Sarthi/lakerek/main/install.sh | bash
```
`bash ~/.lakerek/install.sh --remove` takes it away again.
The game window works there too, with 3D. On Linux it needs X11 and FreeType, which nearly every desktop has
(if not: `sudo apt install libx11-6 libfreetype6`). `sound` only rings the bell of the terminal there.
Python needs its shared library (on Linux: `sudo apt install libpython3-dev`), and a small database file needs SQLite (`libsqlite3-0`).

### Browser pages
`lakerek web game.lak` makes `game.html`, one file that runs in any browser, on phones too.
Games use a canvas (3D works too), `save`/`load` use the browser's storage, and `ask`
shows a text box. Python runs inside the page (Pyodide): numpy, pandas and any library
made only of Python code load by themselves. The page needs internet the first time,
to load Python. Web server words only work in an exe.

### Your own names
A name you make always wins over a word of Lakerek's. Variables, functions and parts of a thing can be called
`line`, `show`, `start`, `end`, `red`, `wait`, `list`, `length`, `save` and so on:
```lakerek
start = 9
end = 17
function line name, hours = return "{name}: {hours}"
print(line("Open", end - start))
```
Only the bones of the language, like `if`, `loop`, `function` and `return`, can't be names.

Which variables belong to whom:
- A variable of the main program is there for every function. A function can read it and change it.
- A variable that's only made inside a function belongs to that function: each call gets its own.
- When both use the same name, look at the function. If it makes the variable with `=` before it reads it, and gives it back with `return`, it has its
  own. The one in the main program stays as it is.
- You can also just say it: `own total = 0` is only for this function, and `shared total = 0` is the program's one.
```lakerek
total = 0
function sell price = 
  shared total = total + price
end function
function average_of numbers =
  own total = sum(numbers)
  return total / length(numbers)
end function
sell 40
print(average_of([10, 20]), total)      # 15 40
```
See `examples/my_names.lak`.

### Functions for any kind of value
A function you write works with whatever you give it. Lakerek makes a version for each kind by itself, so everything is still checked before
the program runs, and nothing gets slower.

```lakerek
function last_of things = return things[length(things)]
print(last_of([1, 2, 3]) + 1)            # 4
print(last_of(["Asha", "Ben"]) + "!")    # Ben!

thing cat has name
thing dog has name
function hello who = return "hi {who.name}"
print(hello(cat("Tom")), hello(dog("Rex")))
```

If you say the kind, like `things as list of number`, only that kind is let in. `as anything` says in words that all of them are fine.

### Functions for functions
A function can be given to another function, which then calls it. Or say what to do with each one, with `item`, the way `each` and `only` work.

```lakerek
function change all, how =
  out = []
  loop x in all
    add how(x) to out
  end loop
  return out
end function
function double n = return n * 2

extra = 5
print(change([1, 2, 3], double))         # [2, 4, 6]
print(change([1, 2, 3], item + extra))   # [6, 7, 8]
print(change(["a", "b"], upper))         # [A, B]
```

A function is for calling, so it can't be kept in a variable or a list.

### Rules to know
- A variable keeps one kind of value. If `age` starts as a number, it stays a number.
- [Your own names](#your-own-names) says which variables a function shares with the rest of the program.

## Speed
Lakerek 4.1 is about as quick as Rust that was tuned for speed. Here are some of the 21 programs that are measured, in milliseconds, so less is better:

| program | Lakerek | tuned Rust | Lakerek takes | Lakerek on one core |
|---|---|---|---|---|
| 3 million lines put together in one text | 52 | 155 | 3.0x quicker | 52 |
| 3 million payments between 50,000 accounts | 362 | 1030 | 2.8x quicker | 365 |
| sort 3 million numbers | 109 | 118 | 8% less time | 130 |
| find primes by trying every divisor | 286 | 282 | about the same | (both use every core) |
| planets that pull at each other | 323 | 314 | about the same | 329 |
| two tables of 700 by 700, multiplied | 25 | 20 | 25% more time | (both use every core) |
| 1,000 trees of small things, made and counted | 128 | 34 | 3.8x slower | (both use every core) |

The first ones are quicker because sorting, text and dictionaries were made quick once, and every program gets that. Trees of small things and grids of tiny numbers are still slower.
All the numbers, how to read them honestly, and how to measure your own program are in [speed](docs-speed.md).

## How it works
`compiler/src/main.rs`: reads your words into tokens, builds a tree of your
program, works out the type of every value (number/text/true-false) before it runs,
then hands machine-code generation to LLVM (the same optimiser Rust uses).
`compiler/src/prelude.rs` is the small runtime added to every program. The other `prelude_` files are only added when a program uses them.

After changing the compiler: `cd compiler` then `cargo build --release`, and copy
`target/release/lakerek.exe` up into this folder. Then run the tests, like `lakerek test tests/core.lak`.

## Licence

Lakerek is open source, under [Apache 2.0 with the LLVM exception](LICENSE). Use it, change it and share it for free.
The programs you make with it are your own, and the exception means you don't have to put Lakerek's licence in them.

The name Lakerek isn't part of the licence. If you share a changed version, give it a different name and keep the credit. The [name rules](NAME-RULES.md) say what's fine.
