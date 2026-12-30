# Learn Lakerek in 26 short lessons

Rather learn by trying? Type `lakerek play`: it opens a page with 17 lessons you do right there.

Each lesson has a little program to type, and a challenge at the end.
Save each program as a `.lak` file and run it with:

```
lakerek run lesson1.lak
```

Made a mistake? Lakerek tells you what's wrong in plain English, and usually how to fix it.

---

## Lesson 1: Say hello

```
print("hello world")
print("my name is", "Sam")
```

`print` shows things on the screen. Put text in quotes. Commas put a space between things.

**Challenge:** print your name and your favourite game on two lines.

---

## Lesson 2: Variables

A variable is a name that holds a value.

```
age = 16
name = ask("what's ur name? ")
print("hi", name)
print("next year u will be", age + 1)
```

`ask` waits for the user to type something. It always gives back text, so use
`number(...)` to turn it into a number:

```
age = number(ask("how old r u? "))
```

Or use `input` (same as `ask`) and `int.input`, which asks for a whole number and
keeps asking until they type one:

```
name = input("name? ")
age = int.input("how old r u? ")
```

You can put values straight into text with `{ }`:

```
print("{name} is {age} years old")
```

**Challenge:** ask for two numbers and print what they add up to.

---

## Lesson 3: Making choices

```
age = 15
if age < 13, print("kid")

if age < 13
  print("kid")
else if age < 20
  print("teen")
else
  print("adult")
end if
```

Inside a check, `=` means "is equal to": `if name = "Sam"`.
Join checks with `and` / `or`, flip one with `not`.

When you check one value against lots of answers, `check` is neater:

```
check day
is 1, print("monday")
is 6 or 7, print("weekend")
otherwise
  print("a weekday")
end check
```

**Challenge:** ask for a score out of 100 and print a grade.

---

## Lesson 4: Loops

```
loop 3
  print("hi number", count)
end loop
```

`loop 3` runs 3 times. `count` is which time it is: 1, 2, 3.

`loop` on its own runs forever. Leave it with `loopend`:

```
guess = 0
loop
  guess = number(ask("guess my number: "))
  loopend if guess = 7
  print("nope!")
end loop
print("u got it!")
```

Count between any two numbers, forwards or backwards:

```
loop year from 2020 to 2025, print(year)
loop i from 10 down to 1, print(i)
print("Lift off!")
```

Go through a list, or keep going while something is true:

```
loop friend in ["Sam", "Jo", "Max"]
  skip if friend = "Jo"
  print("hey " + friend)
end loop

lives = 3
loop while lives > 0
  lives -= 1
end loop
```

`skip` goes straight on to the next round.

**Challenge:** print the 7 times table, from 7 to 70.

---

## Lesson 5: Functions

A function is a set of steps with a name.

```
function greet person =
  print("hey", person)
  print("welcome!")
end function

function double n = n * 2

greet "Sam"
print(double 21)
```

Short functions fit on one line. A longer one ends with `end function`.
Use `return` to give a value back.

Variables made inside a function belong to it, so two functions can both use
a name like `total` without getting mixed up.

**Challenge:** write `function square n` and print the squares of 1 to 10.

---

## Lesson 6: Lists

```
names = list("Sam", "Alex")
add "Jo" to names
print(names 1)          # the 1st one: Sam
print(length(names))    # 3
loop names
  print(count, item)
end loop
sort(names)
print(join(names, ", "))
```

`item` is each thing in the list as the loop goes round.
`part(names, 2, 3)` gives the 2nd to the 3rd.

**Challenge:** make a list of 5 scores and print the biggest one.

---

## Lesson 7: Dictionaries

A dictionary looks things up by a name, like a phone book.

```
ages = dictionary("Sam", 16, "Alex", 15)
ages "Jo" = 17
print(ages "Sam")
if ages has "Jo", print("Jo is here")
loop ages
  print(item, "is", ages item)
end loop
```

**Challenge:** keep a dictionary of 3 friends and their favourite colours.

---

## Lesson 8: Things

A thing groups values that belong together, like a player's name and health.
Things can have their own functions, which use `me` for the thing itself.

```
thing player has name, health

function player.hit amount =
  me.health = me.health - amount
end function

hero = player("Sam", 100)
hero.hit 30
print(hero.name, "has", hero.health, "health")
print(hero)
```

**Challenge:** add `function player.heal amount` and use it.

---

## Lesson 9: A game window

```
window 400 300 "Catch"
x = 200
loop
  if pressed left, x = x - 5
  if pressed right, x = x + 5
  box x 260 60 15 green
  circle 200 100 20 yellow
  write 10 10 "use the arrow keys" white
end loop
```

The forever loop draws the picture again 60 times a second.
Colours: red, green, darkgreen, blue, sky, yellow, orange, purple, pink, white,
black, gray, darkgray, cyan, brown, sand, or a code like `"#ff8800"`.

**Challenge:** make the yellow circle fall, and move it back to the top when it reaches the bottom.

---

## Lesson 10: Put it on the web

```
lakerek web game.lak
```

This makes `game.html`. Open it in any browser, on a phone too, or send it to a friend.
On a phone, buttons for the keys it uses appear by themselves.
The same program works as an exe and as a web page.

For 3D, use `camera x y z turn look` and `cube x y z colour`. See `projects/cubiland.lak`.

**Challenge:** turn your lesson 9 game into a web page and open it.

---

## Lesson 11: When things go wrong

`try` catches a mistake so your program keeps going:

```
try
  age = number(ask("age? "))
if it fails
  print("that wasn't a number:", problem)
end try
```

When a program has mistakes, Lakerek shows them and asks if it should fix them for you. Type `y`, and it shows you every
line it changed. It happens on your own computer. Changed your mind? `lakerek undo game.lak` puts the program back.
You can also ask for it yourself:

```
lakerek fix game.lak
```

To see what your program is doing, put `pause` on any line. The program stops
there and shows every variable. Or step through the whole program one line at a time:

```
lakerek debug game.lak
```

Press Enter for the next line, `v` to see the variables, `c` to keep running.

To check your functions keep working, write tests:

```
function double n = n * 2

test "doubling works"
  expect double(4) = 8
  expect double(0) = 0
end test
```

Run them with `lakerek test file.lak`.

**Challenge:** add a `pause` inside a loop and watch a variable change.

---

## Lesson 12: Bigger programs

Split a big program into files and import them:

```
# monsters.lak
thing monster has name, health

# main.lak
import "monsters.lak"
goblin = monster("Goblin", 30)
```

And use any Python library:

```
import random
import numpy as np
print(random.randint(1, 6))
print(np.arange(1, 6) * 2)
```

If a library isn't installed yet, Lakerek offers to install it for you.

Lakerek comes with some packages too. See them with `lakerek packages`:

```
import "maths"
print(average(list(4, 8, 6)))
print(is_prime(13))
```

Want two things to happen at the same time? `start` runs a function in the background:

```
function countdown n =
  loop n
    print(n - count + 1)
    wait 1
  end loop
end function

start countdown 3
print("the countdown is running")
wait for all
print("go!")
```

**Challenge:** move your functions into their own file and import it.

---

Next: read `README.md` for every word Lakerek knows, and look in `projects/` for full games.

---

## Lesson 13: Prove your code is right

A test tries a few inputs. A proof covers every input there is.

```
import "proof"

function share_sweets sweets, kids =
  needs kids > 0
  promise result * kids <= sweets
  return floor(sweets / kids)
end function

print(share_sweets(10, 3))
```

`needs` is what must be true before. `promise` is what's always true after. Now run:

```
lakerek prove file.lak
```

Take out the `needs` line and try again: Lakerek finds the input that breaks it (0 kids).

In a loop, `always` says what's true every time round:

```
import "proof"

function add_up n =
  needs counting(n)
  promise result = n * (n + 1) / 2
  total = 0
  loop n
    total += count
  end loop
  return total
end function

print(add_up(100))
```

This one needs no `always`: Lakerek works it out by itself.

**Challenge:** write a function that gives back the smaller of two numbers, with promises, and prove it.

---

## Lesson 14: Make a page

```
score = 0

page "Score"
  text "Score: {score}" big
  button "Add one", score += 1
  if score >= 10
    text "You win!" green
  end if
end page
```

Press F5 and it opens in your browser. The page changes by itself when `score` changes.

**Challenge:** add a `Start again` button and a box for the player's name with `input name "Name"`.

---

## Lesson 15: Make a web API

```
scores = []

when post "/scores" number points
  add points to scores
  return sum(scores)
end when

when get "/scores"
  return scores
end when

serve 8080
```

Run it, open http://localhost:8080/docs and try both routes there.

**Challenge:** add `when get "/best"` that gives back the biggest score.

---

## Lesson 16: 3D shapes

```
window 800 480 "Planets"
loop
  t = seconds()
  camera 0 4 -9 0 -20
  light 0 6 -4
  ball 0 0 0 1.5 yellow
  ball sin(t * 60) * 4, 0, cos(t * 60) * 4, 0.6, sky
end loop
```

Make it a page with `lakerek web planets.lak`, and your graphics card draws it.

**Challenge:** give the blue planet a small gray moon.

---

## Lesson 17: Easy words

Lakerek has lots of little words that save you work:

```
print(capital("hello") + ", today is " + weekday(today()))
print("Only " + plural(days_between(today(), "2027-01-01"), "day") + " to go")
print("That costs " + rupees(149 * 3))

loop 5
  print(if chance(50) then "win!" else "lose", "you rolled", dice(6))
end loop

if yesno("Shall I talk?"), say("hello there")
```

They're all in the README under "Easy words".

**Challenge:** ask someone for their birthday (like 2012-05-30) and say which weekday they were born on.

---

## Lesson 18: An app for your phone

```
where = "Play"
score = 0

# four triangles make a pyramid: 9 numbers for each one
pyramid = [0,1,0, -1,0,1, 1,0,1,  0,1,0, 1,0,1, 1,0,-1,  0,1,0, 1,0,-1, -1,0,-1,  0,1,0, -1,0,-1, -1,0,1]

page "Pyramid"
  theme "dark" orange
  tabs where ["Play", "Score"]
  if where = "Play"
    model pyramid "A pyramid" orange
    button "Add one", score += 1
  else
    text "Score: {score}" big
  end if
end page
```

Drag the pyramid to turn it. Open it on something narrow and the tabs move to the bottom, like in a real app.

**Challenge:** put a square picture called `icon.png` next to the file and add `app "Pyramid" "icon.png"`.

---

## Lesson 19: Shorter ways to write things

Give an input a ready-made value, and you can leave it out. You can also say which input you mean:

```
function pizza size or 12, topping or "cheese" =
  return "{size} inch {topping} pizza"
end function

print(pizza())
print(pizza(topping = "mushroom"))
```

Take a list apart, or swap two things, in one line:

```
first, last = split("Ada Lovelace", " ")
print("{last}, {first}")
low, high = 9, 2
if low > high
  low, high = high, low
end if
print(low, high)
```

Checks can be written in words, and an `if` with both halves fits on one line:

```
score = 7
if score is between 5 and 10 then print("good") else print("try again")
if score is not 7, print("no")
if "a" is in ["a", "b"], print("found it")
```

A long list or dictionary can go over many lines:

```
prices = dictionary(
  "boat", 1299,    # the big one
  "frog", 499
)
print(prices["frog"])
```

Things that can go wrong get a backup:

```
answer = "ten"
age = number(answer) or else 0
print(age)

function open_shop money =
  must money > 0, "you need some money first"
  at the end, print("the shop is closed")
  print("welcome")
end function

open_shop 5
```

And you can build a thing on another thing:

```
thing pet has name, energy or 10
thing dog is a pet has tricks or 0

function pet.play =
  me.energy -= 3
end function
function dog.learn =
  me.tricks++
  me.play()
end function

rex = dog("Rex")
rex.learn()
print(rex)
```

**Challenge:** make `choices size has small, medium, large` and a `check` that gives a price for each one. Leave one out and see what Lakerek says.

---

## Lesson 20: Use C, C++ and Rust

Some work is already written in another language, or has to be as fast as possible. Save this as `fast.c`:

```c
double average_speed(double *speeds, int how_many) {
  double total = 0;
  for (int i = 0; i < how_many; i++) total += speeds[i];
  return how_many ? total / how_many : 0;
}
```

Then use it from Lakerek like any other function:

```lakerek
import "fast.c"
print(average_speed([12, 15, 9]))
```

It works the same with `fast.cpp` and `fast.rs`. For Python, write `import math` or any library you have.

**Challenge:** write a C function that takes `const char *name` and gives back the number of letters in it.

---

## Lesson 21: A whole website

Make a folder called `site` with a file called `index.lak`:

```
likes = 0

page "My site"
  tag "h1" "Hello, I make **cubes**"
  tag "p" "See [all of them](/cubes.html)."
  tag "button"
    set "class" "big"
    on "click", likes++
    text "{likes} likes"
  end tag
end page
```

`tag` makes any piece of a page: write what it is, then its words. Add a `cubes.lak` next to it, then run:

    lakerek run site

Your website opens, and changes each time you save. When you like it, make the finished one:

    lakerek web site

The finished website is in `site/ready`. Its words are already in the pages, so search engines can read them.

**Challenge:** put the menu in its own file, `menu.lak`, as a function, and import it in both pages.

---

## Lesson 22: Put it on the internet

A server from lesson 15 can run online, with your computer off. First try it in a pretend cloud on your own computer:

    lakerek cloud server.lak

When it works, put it online. It's free, and Lakerek asks before anything is sent:

    lakerek publish server.lak

Never write a password in your program. Give it to the online copy like this, and read it with `env("EMAIL_PASS")`:

    lakerek secret server.lak EMAIL_PASS

**Challenge:** make a server with `/hits` that counts how many times it was opened, and keep the number with `save`.

---

## Lesson 23: Lists of things

```
thing player has name, score, bag

team = [player("Sam", 4, ["map"]), player("Asha", 9, []), player("Jo", 7, ["rope", "lamp"])]

add "torch" to team[2].bag
team[1].score += 2

sort team by item.score down
loop p in team
  print("{count}. {p.name}: {p.score} points, {length(p.bag)} things")
end loop

print("Carrying something:", each(only(team, length(item.bag) > 0), item.name))
```

`only` keeps the ones that fit, `first_where` gives you just the first of them, `each` makes a new list out of an old one, and `item` is the one it's looking at.

**Challenge:** make a `grid(3, 3, "-")`, put an X in the middle, and print it row by row.

---

## Lesson 24: Play together

```
live names = []
live drums = 0
name = ""

page "Drum room"
  text "{people()} people here" gray
  text "{drums} drums" big
  button "Drum"
    drums += 1
    beep
  end button
  input name "Your name"
  button "Sign the wall"
    if trim(name) != "", add name to names
    name = ""
  end button
  loop names, text item
end page
```

Run it, then open the link again in another tab: both show the same thing. Now try it with your phone:

```
lakerek share lesson24.lak
```

`live` values belong to everyone. `name` isn't live, so each person types their own.

**Challenge:** make a `thing painter has name, tint` and let each person pick a colour for their name.

---

## Lesson 25: Remember it for next time

```
saved best = 0
saved names = []

print("Best so far: {best}")
loop name in names, print("Played before: {name}")

name = ask("Your name? ")
if not (names has name), add name to names

score = random(1, 100)
print("{name} got {score}")
if score > best
  best = score
  print("A new best!")
end if
```

Run it a few times. `saved` values are still there the next time, with nothing to load or save.
The `0` and the `[]` are only for the very first run. The values live in `lesson25_saved.json`,
next to the program: delete it to start again. A web page keeps them in the browser.

Is the text already somewhere, like in a file or on a server? `read_things` turns it into your own things:

```
thing cake has name or "", price or 5

cakes = read_things(cake, '[{"name": "Tea cake", "price": 40}, {"name": "Plain"}]')
loop c in cakes, print("{c.name} costs {c.price}")
```

**Challenge:** save who holds the best score too, and print their name with it.

---

## Lesson 26: A little shop

```
lakerek new myshop shop
lakerek run myshop/index.lak
```

That's a whole shop: things to buy, a cart that's still there tomorrow, and orders sent to you on WhatsApp.
Open `myshop/index.lak` and change the first lines: the shop's name, your number, and what you sell. The parts to notice:

- `saved cart = []` keeps the cart for next time.
- `popup show_cart "Your cart"` is open while `show_cart` is yes.
- `table cart "name qty price"` shows the list. Click a heading to sort it.
- `notice "It's in your cart"` says so for a moment.

`lakerek web myshop` makes it a website you can put online.

**Challenge:** give each `good` a picture, and show it with `picture g.photo g.name`.

More for a shop: `stars 4.5 "12 reviews"`, `slides ["mug.jpg", "boat.jpg"] "Our mugs"`, `fold "How long does it take?"` and
`share_it "Look at this!"`. They're all in the README, under pages.

---

## Lesson 27: A world bigger than the window

```
lakerek new mycave cave
lakerek run mycave/main.lak
```

Walk with the arrow keys, a game controller, or the buttons on a phone. Now open `mycave/main.lak`. The cave is just text:

```
fixed cave = [
  "########",
  "#P..o.D#",
  "########"
]
```

`#` is a wall, `o` a coin, `D` the door and `P` where you start. Draw your own, with rows of the same length. The parts to notice:

- `draw_map(level, size, colours)` draws a square for each letter that has a colour.
- `map_hit(cave, x, y, 24, 24, size, "#")` is yes when a box of 24 by 24 would touch a wall, so you don't walk through it.
- `camera_follow x y` keeps you in the middle. After `camera_off`, the score stays in its corner.
- `effect`, `float_text` and `shake` make it feel alive.

**Challenge:** add a letter `K` for a key, and only open the door for someone who has it.
