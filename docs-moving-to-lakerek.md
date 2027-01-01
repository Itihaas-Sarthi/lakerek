# Moving to Lakerek

You have programs in Python, JavaScript or TypeScript. You don't have to throw them away, and you don't have to move everything at once.

- **Turn a file into Lakerek**: `lakerek convert shop.py`
- **Keep the old program, and call Lakerek from it**: `lakerek library prices.lak`

## Turn a file into Lakerek

```
lakerek convert shop.py
lakerek convert shop.js
lakerek convert shop.ts
```

You get `shop.lak`. Your own file isn't changed. If there's already a `shop.lak`, you get `shop-2.lak`.

This Python:

```python
stock = {"mug": 3, "lamp": 0, "pen": 12}

def price(name, off=0):
    full = len(name) * 50
    return full - off

for name, n in stock.items():
    if n == 0:
        print(f"No {name} left")
    else:
        print(f"{n} x {name}, {price(name)} each")
```

becomes this Lakerek:

```lakerek
stock = {"mug": 3, "lamp": 0, "pen": 12}

function price name, off or 0 =
  full = length(name) * 50
  return full - off
end function

loop name, n in stock
  if n = 0
    print("No {name} left")
  else
    print("{n} x {name}, {price(name)} each")
  end if
end loop
```

It works by rules, on your own computer. There's no AI in it, and your file isn't sent anywhere.

## What it tells you

After each file you see something like this:

```
Made api.lak
  11 lines of 14 turned into Lakerek.
  3 lines are left for you to do by hand. Look for TODO in the file:
    line 5 to 7    the mark @before_request above a function
  Worth a look:
    line 16: Lakerek answers with status 200 here, and not 201
```

- **TODO**: it couldn't turn this part. The old code is in the new file as a note, with the reason under it. It doesn't guess.
- **Worth a look**: it turned this part, but the two languages do it a little differently. Read these lines.
- At the end, Lakerek checks the new file and says if there are mistakes. A TODO often makes the lines after it wrong too, so do the TODOs first.

**Then run both programs with the same input, and compare.** Do this before you use the new one. The converter is careful, but it can't try your program for you.

## What it can turn

- sums, text, lists, dictionaries, sets, loops, checks, functions and classes
- lists made on one line, `map`, `filter`, `sorted` and `sort` with a small function
- f-strings and `${ }`, with things like `:.2f`
- reading and writing files, JSON, problems (`try`), random numbers
- small servers made with Express or Flask
- the types of TypeScript

## What it can't turn

These become a TODO:

| in the old program | what you can do |
|---|---|
| patterns (regular expressions) | use `contains`, `split` and `replace`, or the patterns in the [README](README.md) |
| functions that are kept in a name, a list or a dictionary | call the function by its own name |
| functions inside functions that change a name outside | use `shared`, or a thing with its own functions |
| Python functions that `yield` without ever ending | use a loop |
| threads, `setTimeout`, `Promise.all` | see the parts about doing things at the same time in the [README](README.md) |
| one name that's a number first and a text later | use two names |
| a number that can also be `None` or `null` | use a number that can't happen, like `-1`, or a yes/no next to it |
| `eval`, decorators, middleware | write it out |
| `&` and `<<` on numbers, `flat`, `splice`, lists made with two loops on one line | write a loop |

Web pages (HTML, and JavaScript that changes a page) aren't turned either. A `.css` file is: `lakerek convert style.css` makes looks of it.

## Small differences

The converter says so when it meets one of these:

- A number exactly halfway, like 2.5, is rounded up. Python takes the even one.
- `0.1 + 0.2` shows `0.3`. The sum itself is the same as in Python and JavaScript, it's only shown neater.
- Node puts a long list on several lines. Lakerek keeps it on one.
- JSON has no spaces after `:` and `,`.
- A server answers 200 where yours said 201. When something isn't sent, it answers 400 by itself. A problem is sent as `{"problem": "..."}`.
- A new server only answers your own computer. Write `, everyone` after its number for the whole network.

A Python library that you `import` keeps working: it runs as Python, inside the Lakerek program.

## One piece at a time

A big program doesn't have to move in one go:

1. Pick one small part that does sums or changes text, and has few ties to the rest.
2. Convert it, and compare the answers.
3. Make a library of it and call it from your old program, as below.
4. When that works well, take the next part.

If it doesn't work out, go back to the old part. Nothing of it was changed.

## Use Lakerek from your old program

Say this is `prices.lak`:

```lakerek
# The price with tax on top
function add_tax price as number, rate as number gives number = round(price * (1 + rate), 2)

function greet name as text gives text = "Namaste {name}!"

function withdraw balance as number, amount as number gives number =
  if amount > balance, fail("There's only {balance} left")
  return balance - amount
end function
```

```
lakerek library prices.lak
```

You get a folder `prices_library` with the library itself (`prices.dll` on Windows, `libprices.so` on Linux, `libprices.dylib` on a Mac)
and a small file for each language. Say what every input is (`as number`) and what comes back (`gives number`).
Make the library on the same kind of computer as the one that will use it.

### C#

Add `Prices.cs` to your project and put the library next to your program.

```csharp
using System;
using PricesLibrary;

public static class Program
{
    public static void Main()
    {
        Console.WriteLine(Prices.AddTax(100, 0.18));
        try { Prices.Withdraw(10, 20); }
        catch (LakerekProblem e) { Console.WriteLine(e.Message); }
    }
}
```

Your program has to be a 64-bit one. In .NET 5 or newer your things become C# classes, and lists and dictionaries work too.
In the older .NET Framework, use the functions that end in `Json` for those: they take and give JSON text.

### Rust

Put `prices.rs` next to your `main.rs`, and the library next to the finished program. No crates are needed.

```rust
mod prices;

fn main() -> Result<(), String> {
    println!("{}", prices::add_tax(100.0, 0.18)?);
    if let Err(problem) = prices::withdraw(10.0, 20.0) {
        println!("{}", problem);
    }
    Ok(())
}
```

Is the library somewhere else? Put its whole path in the setting `PRICES_LIBRARY`. Things, dictionaries and lists of text go in and out as JSON text.

### Go

**We haven't tried this one yet.** It's written by the same rules as the others, but there was no Go on the computer where it was made. Try it well first.

Copy `prices.go`, `prices.h` and the library into a folder `prices` in your project. Go needs a C compiler for this.

```go
package main

import (
	"fmt"
	"yourproject/prices"
)

func main() {
	total, err := prices.AddTax(100, 0.18)
	fmt.Println(total, err)
}
```

Every function also gives an error, which is `nil` when all went well.

### Other languages

The same folder has files for C, C++, Java (22 or newer), JavaScript, TypeScript and Python. Each file starts with a few lines about how to use it.

## What we tried

- 16 programs in Python, JavaScript and TypeScript: the Lakerek gives exactly the same output as the original.
- A small Express server and a small Flask server: the old one and the new one got the same questions and gave the same answers. The tests use small
  stand-ins for Express and Flask, not the real ones.
- The library from Rust and from C#, with many threads at once.

These are in `tests/convert`. Your programs are different from ours, so compare them yourself.
