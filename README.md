# Lakerek

A programming language in simple English that compiles to a real native `.exe`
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

You need [Rust](https://rustup.rs), because Lakerek uses it to make fast programs. Then:

```
git clone https://github.com/Itihaas-Sarthi/lakerek
cd lakerek/compiler
cargo build --release
```

Copy `target/release/lakerek.exe` up into the `lakerek` folder (it has to sit next to `packages`),
and add that folder to your PATH, so you can type `lakerek` anywhere. Now try:

```
lakerek run examples/hello.lak
```

New to it? Start with [TUTORIAL.md](TUTORIAL.md): 18 short lessons.

New in 1.0: code that's [proven right](#proven-code), [web APIs](#web-apis), [pages](#pages)
that redraw themselves, and [3D shapes](#3d) drawn by your graphics card.

## Run a program

```
lakerek run examples/hello.lak      # compile + run (reruns are instant, it caches)
lakerek run tidy.lak photos fast    # words after the file go to args()
lakerek build examples/hello.lak    # makes hello.exe you can share
lakerek web examples/hello.lak      # makes hello.html that runs in any browser
lakerek prove examples/proven.lak   # prove the promises in a file
lakerek debug examples/hello.lak    # run it one line at a time
lakerek test tests/core.lak         # run the test blocks in a file
lakerek format game.lak             # tidy spacing and indenting
lakerek search game                 # find a package
lakerek get <name, link or folder>  # get a package
lakerek packages                    # list the packages you can import
lakerek check examples/hello.lak    # only look for mistakes
```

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

**In VS Code**: install the extension with `code --install-extension vscode/lakerek.vsix`, then
open any `.lak` file. Every time you press Enter, the file is checked. Mistakes go red, with the
explanation at the end of the line. Click the lightbulb (or press Ctrl+.) to fix one, and press F5
or the play button to run. If `lakerek` isn't on your PATH, put where it is in the setting `lakerek.path`.

See `examples/mistakes.lak` for a file full of mistakes on purpose.

The PC that makes programs needs Rust. The `.exe` files it makes run on any Windows PC.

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
  print("hi", count)        # count goes 1, 2, 3, 4, 5
end loop

loop                        # runs forever...
  age = age + 1
  loopend if age = 20       # ...until this is true
end loop

loop 10
  skip if count % 2 = 0     # go straight on to the next round
  print(count)              # 1, 3, 5, 7, 9
end loop

loop friend in ["Sam", "Jo"], print("hey " + friend)
loop while age < 25, age += 1                      # also:  loop until age = 25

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

### Maths
`+`  `-`  `*`  `/`  `%` (remainder). `+` on text joins it: `"score: " + 5`.
`score += 1` is short for `score = score + 1`. `-=`, `*=` and `/=` work too.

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
| `list(...)` `pick(list)` | make a list, choose a random thing from it |
| `save(file, x)` `load(file)` | write to a file (missing folders are made for you), read it back |
| `red(x)` ... `cyan(x)` `clear()` `beep()` `sound(hz, secs)` | colours and sounds |
| `split(t, ",")` `replace(t, "a", "b")` `isnumber(t)` `safe(t)` | text helpers (`safe` makes text OK to put in a web page) |
| `append(file, t)` `readlines(file)` `now()` | add a line to a file, read all lines, the date and time |
| `window` `circle` `box` `line` `write` `pressed` `mousex` `mousey` `click` `rightclick` | game window |
| `camera` `cube` | 3D |
| `listen` `visitor` `method` `posted` `reply` `reply_file` `notfound` | web server |
| `dictionary(...)` `keys(d)` | dictionaries |
| `part(x, 2, 4)` | a piece of text or a list, from the 2nd to the 4th |
| `sort(list)` `reverse(list)` `join(list, ", ")` | sort or flip a list, stick it together as text |
| `sum(list)` `average(list)` `biggest(list)` `smallest(list)` | maths on a list of numbers |
| `unique(list)` `shuffle(list)` | a list without repeats, mix a list up |
| `min(a, b)` `max(a, b)` `power(2, 10)` `ceiling(2.1)` | more maths |
| `upper(t)` `lower(t)` `trim(t)` `starts(t, "a")` `ends(t, "a")` | more text helpers |
| `find(x, "Sam")` | the place of something in a list or text, 0 if it isn't there |
| `seconds()` | the clock in seconds, for timing and moving things |
| `json(x)` `dig(t, "player.name")` `dig_all(t, "players.name")` | make JSON, take one thing out of JSON, take a list out |
| `fetch(url)` `send(url, x)` | read a web address, send something to one |
| `mix(a, b, 0.5)` `clamp(x, 0, 100)` `fill(0, 50)` | halfway from a to b, keep x between 0 and 100, a list of 50 zeros |
| `args()` `env("NAME")` `files("folder")` `exists("a.txt")` `command("dir")` | the computer (exe only, `exists` works everywhere) |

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
| `chance(30)` `dice(6)` `coin()` | true 30 times out of 100, 1 to 6, "heads" or "tails" |
| `distance(x, y, x2, y2)` `touching(x, y, r, x2, y2, r2)` | how far apart, are two circles touching |
| `approach(x, 100, 5)` `smooth(0.3)` | moves x up to 5 closer to 100, a gentle start and stop from 0 to 1 |
| `today()` `timenow()` | "2026-12-23", "14:05" on your own clock |
| `weekday(d)` `nicedate(d)` | "Wednesday", "23 December 2026" |
| `add_days(d, 7)` `days_between(today(), "2027-01-01")` | another day, how many days |
| `yesno("Again?")` `menu("What now?", ["Play", "Quit"])` | asks until the answer makes sense |
| `say("hello")` | the computer says it out loud |
| `secret(12)` | 12 letters and digits nobody can guess, for passwords and codes |
| `hash(t)` | a fingerprint of some text (SHA-256). Not enough on its own to store passwords |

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
print(names 1)            # the first one: Sam
names 1 = "Samuel"        # change the first one
print(length(names))      # how many
if names has "Jo", print("Jo is here")
print(pick(names))        # a random one

loop names                # goes through each thing
  print(count, item)      # count = its number, item = the thing
end loop

scores = []               # an empty list, same as list()
add 10 to scores
```
Square brackets work too: `names = ["Sam", "Alex"]`, `names[1]`, `names[1] = "Bo"`, `split(line, ",")[2]`.
A list holds one kind of thing (all numbers, or all text). `word 1` gives the
first letter of some text, and `word has "a"` checks inside text too.

### Save + load
```
save("best.txt", 120)
best = load("best.txt")     # gives back text ("" if the file isn't there yet)
```

### Colours + sounds
```
print(red("game over"))     # also green, yellow, blue, purple, cyan
clear()                     # wipes the screen
beep()
sound(440, 0.5)             # a 440 Hz note for half a second
```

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
- `mousex()`, `mousey()` and `click()` read the mouse.

See `examples/game.lak` (a catch game) and `examples/stars.lak` (a picture).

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
  t = seconds()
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
| `bigscreen "My game"` `screenwide()` `screentall()` | a window as big as the page, and its size right now |
| `tapped space` `typed()` `wheel()` | pressed just now (once, not held), letters typed, mouse wheel |
| `frametime()` | seconds since the last picture. Multiply speeds by it and things move the same on every screen |
| `grab_mouse()` `free_mouse()` `movedx()` `movedy()` | hide the mouse and look around with it |
| `wipe()` `see_through 0.5` `roundbox x y w h r red` | clear the picture, see-through drawing, a box with round corners |
| `letter_size 24` `letters_from "middle"` `textwide(t)` | how writing looks, and how wide it is |
| `sprite(pixels, 16, 16)` `stamp(picture, x, y, w, h)` | make a picture from numbers, draw it |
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
- `share "site"` gives out the files in a folder. Hidden files and paths outside it are refused.
- `visit("/hello/Sam")` asks your own API without starting it, so you can use it in a `test`.
- `needs` lines from `import "proof"` work in routes too: `needs amount > 0`.
- A mistake in one route answers "problem" and the server keeps going.
- `serve 8080` only answers your own computer. `serve 8080, everyone` answers your network too, so add your own login check first.
- Requests run one at a time, so two of them can't change a list at the same moment.

#### Logins and safety
| word | what it does |
|---|---|
| `lock(password)` | turns a password into text that's safe to save. It can't be turned back |
| `unlocks(password, locked)` | true when it's the right password |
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
| `progress score 100 "Next level"` | how far along something is |
| `input pass "Password" hidden` | a box that shows dots |
| `tabs where ["Shop", "Cart"]` | buttons to switch between parts of the page. On a phone they sit at the bottom. It changes `where` |
| `grid` ... `end grid` | as many side by side as fit |
| `model "boat.glb" "A little boat" orange` | a 3D model you can turn with a finger, the mouse or the arrow keys. The colour can be left out. A list of numbers works too, 9 for each triangle |
| `theme "dark" orange` | dark, light or auto, and the colour of the buttons |
| `app "My shop" "icon.png"` | people can put the page on their home screen, and it still opens without internet |
| `row` `column` `card` ... `end` | side by side, underneath each other, in a box. `gap` leaves some space |

`if` and `loop` work inside a page, and a function that uses these lines is your own page part.
`fetch` and `send` work too, so a page can talk to your API: `share` the page's folder from the
same server and use addresses like `fetch("/players")`.
See `examples/easy_words.lak`, `examples/click_page.lak` and `examples/todo_page.lak`.

### Web server
For full control, answer every visitor yourself:
```
listen(8080)
loop
  page = visitor()                  # waits for someone to open a page
  if page = "/"
    reply("<h1>hello!</h1>")
  else if page = "/hi" and method() = "POST"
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
ages = dictionary("Sam", 16, "Alex", 15)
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
- mistakes in red, with one-click fixes, as before

### Debugging
- Put `pause` on any line: the program stops there and shows every variable.
- `lakerek debug game.lak` stops before every line. Enter = next line,
  `v` = show variables, `c` = keep running, `q` = stop.
- In a browser page, `pause` shows the variables and a Continue button.

### Mac and Linux
The compiler and its programs are plain Rust, so they work on Mac and Linux too:
install Rust (rustup.rs), then in `compiler/` run `cargo build --release`.
Everything works there except the game window, which is Windows-only for now:
use `lakerek web` for games on Mac and Linux. Python needs its shared library
(on Linux: `sudo apt install libpython3-dev`).

### Browser pages
`lakerek web game.lak` makes `game.html`, one file that runs in any browser, on phones too.
Games use a canvas (3D works too), `save`/`load` use the browser's storage, and `ask`
shows a text box. Python runs inside the page (Pyodide): numpy, pandas and any library
made only of Python code load by themselves. The page needs internet the first time,
to load Python. Web server words only work in an exe.

### Rules to know
- A variable keeps one kind of value. If `age` starts as a number, it stays a number.
- Variables the main program uses are shared everywhere. A variable that is only
  made inside a function belongs to that function: each call gets its own.

## Speed
Counting the primes below 2 million (`examples/speed.lak`):

| | time |
|---|---|
| Lakerek | 1.4 s |
| hand-written Rust | 1.0 s |
| Python | 39.8 s |

## How it works
`compiler/src/main.rs`: reads your words into tokens, builds a tree of your
program, works out the type of every value (number/text/true-false) before it runs,
then hands machine-code generation to LLVM (the same optimiser Rust uses).
`compiler/src/prelude.rs` is the tiny runtime added to every program.

After changing the compiler: `cd compiler` then `cargo build --release`, and copy
`target/release/lakerek.exe` up into this folder. Then run the tests, like `lakerek test tests/core.lak`.
