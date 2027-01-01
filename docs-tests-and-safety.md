# Tests and safety

How to know that a program does what it should, and only that.

## Tests

```lakerek
function with_tax price as number, rate as number or 18 gives number =
  if price < 0, fail("a price can't be below 0", "bad price")
  return round(price + rate% of price, 2)
end function

test "tax"
  expect with_tax(100) = 118
  expect with_tax(100, 5) = 105
end test

test "a price below 0"
  said = ""
  try
    x = with_tax(-1)
  if it fails
    said = problem
  end try
  expect said contains "below 0"
end test
```

`lakerek test shop.lak` runs them, and `lakerek test shop` runs every test in a folder. When one fails, the build should stop: the command ends with 1 instead of 0.

### Before and after each test

```lakerek
cart = []

before each test
  cart = ["mug"]
end before

after each test
  save("last_cart.txt", join(cart, ", "))
end after

test "adding"
  add "lamp" to cart
  expect length(cart) = 2
end test

test "a cart of its own"
  expect cart = ["mug"]
end test
```

### Stand-ins

A test shouldn't need the internet, the real clock or somebody's password. Inside a test you can put something else in their place:

| line | what it does |
|---|---|
| `pretend "https://api.bank.com/rate", "83.2"` | every address that starts like this gives this answer |
| `pretend_problem "https://api.bank.com", "500"` | it answers with a mistake. `"it's down"` works too |
| `pretend_time "2027-01-31 09:00"` | `today()`, `timenow()` and `now()` say this |
| `pretend_sign_in "asha@example.com", "admin"` | `signed_in()` and `must_be` think she's there |
| `asked("https://api.bank.com")` | a list of everything the program sent there |

They work for clouds too. The address is what you gave the word: `"s3://my-bucket/"`, `"azure://my-account/"`, `"aws:shop/password"`, the address of a queue,
`"bedrock:"` or `"azure:"`, and `"mailto:"` for `send_email`.

```lakerek
function tell_the_boss total as number =
  cloud_save "s3://my-bucket/{today()}.txt", "today: {total}"
  if total < 100, send_email "boss@example.com", "A quiet day", "Only {total}"
end function

test "a quiet day"
  pretend_time "2027-01-31 18:00"
  pretend "s3://", ""
  pretend "mailto:", ""
  tell_the_boss 40
  expect asked("s3://") = ["PUT s3://my-bucket/2027-01-31.txt today: 40"]
  expect asked("mailto:")[1] contains "Only 40"
end test
```

All of them are gone when the test ends. After the first `pretend` in a test, an address without a stand-in fails, so nothing goes outside by accident.

### How much did the tests run?

```
lakerek test shop.lak --cover
lakerek test shop.lak --cover --need 80
lakerek test shop.lak --cover --lcov lines.info
```

```
The tests ran 18 of 19 lines (94%)
  night_report.lak   94%   not tested: line 48
```

`--need 80` makes the build stop when it's less than 80%. `--lcov` writes the list for tools like Codecov, or your editor.
It counts the lines in functions and `when` blocks. A test doesn't run the main program's own lines, so those aren't counted.
A line that ran isn't the same as a line that's right: 100% says that nothing was forgotten, not that it's all correct. For that, there's [proven code](README.md#proven-code).

## Strict rules

```lakerek
strict rules

function double_it n as number gives number = return n * 2

print(double_it(4))
```

With `strict rules` at the top:

- everything that's [worth a look](README.md#worth-a-look), like a loop that may never end, is a mistake
- every function says what kind each input is, and what it gives back

## Allow

Say what a program may touch outside itself. Everything else is a mistake before it runs, also in the packages it uses.

```lakerek
allow files, internet

save("rate.txt", fetch("https://rates.example.com/usd"))
```

You can allow `internet`, `cloud`, `visitors`, `files`, `database`, `programs`, `settings` and `other languages`, or write `allow nothing`.
If an update of a package starts to use the internet, your build stops and says so.

This is a check when the program is built, not a cage around it while it runs. With `programs` or `other languages` allowed, that other code can do anything.

## needs lakerek

`needs lakerek 3` at the top. Someone with an older Lakerek then reads "This program needs Lakerek 3" and not a strange mistake. (Lakerek 2.2 and older don't know this line yet.)
What stays the same between versions is in [VERSIONS.md](VERSIONS.md).

## Audit

```
lakerek audit shop.lak
lakerek audit shop.lak --sbom parts.json
```

It lists what the program can touch and on which line, every package in it with its fingerprint, and the settings it needs. Then it looks for well-known slips: a password written in the program,
an address that isn't private (`http://`), a visitor's words in a command for the computer, and a server for everyone that never asks who's there.
A password in the program makes the command end with 1. `--sbom` writes the parts as CycloneDX, which other tools read.

It finds well-known slips. It can't promise that a program is safe.

## Packages stay the same

`lakerek get name@v1.2` writes the fingerprint of a package in `packages/lock.txt`. `lakerek get check` says if anything changed since.

## A build server

This is for GitHub Actions. Put it in `.github/workflows/check.yml`, and change `shop` and the address of Lakerek:

```yaml
name: check
on: [push, pull_request]
permissions:
  contents: read
  security-events: write
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      # the place your company keeps its copy of Lakerek
      - uses: actions/checkout@v4
        with: {repository: your-company/lakerek, path: lakerek-source}
      - name: Build Lakerek
        run: |
          cargo build --release --manifest-path lakerek-source/compiler/Cargo.toml
          echo "$PWD/lakerek-source/compiler/target/release" >> "$GITHUB_PATH"
      - name: Mistakes
        run: lakerek check shop --sarif found.sarif
      - name: Tests
        run: lakerek test shop --cover --need 80
      - name: What it touches
        run: lakerek audit shop/main.lak --sbom parts.json
      - name: Show the mistakes on the pull request
        if: always()
        uses: github/codeql-action/upload-sarif@v3
        with: {sarif_file: found.sarif}
```

- GitHub's computers have Rust already. Another build server needs it installed.
- Asking for `security-events` and sending in `found.sarif` works for public repositories. A private one needs GitHub's paid code scanning: leave the last step out there.
- `lakerek test shop.lak --report results.xml` writes the results the way JUnit does, for Jenkins, GitLab and Azure DevOps.
- In a script Lakerek never asks anything. When it could, `LAKEREK_NO_ASK=1` makes sure.
