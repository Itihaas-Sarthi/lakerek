# Lakerek at work

This page is for someone who has to decide: can we use Lakerek here? It says what's there now, and also what isn't.
There's a small example with every part, and each links to a page with more.

## What's there now

**Everyone can read it.** The person who knows the rules of the business can read the program that follows them.

```lakerek
thing order has id as number or 0, customer as text, total as number, paid as yes/no or no

# orders over 10,000 go to a manager first
function needs_yes one as order gives yes/no = return one.total is over 10000

print(needs_yes(order(1, "Asha", 12500)))
```

**Slips are found before the program runs.** Every input has a kind, "it may be nothing" is checked, and
`strict rules` makes every warning a mistake. More in [tests and safety](docs-tests-and-safety.md).

```lakerek
strict rules
allow nothing

function tax_of price as number gives number = return 18% of price

print(tax_of(200))
```

**Servers with a real database.** PostgreSQL or SQLite, a page to try every route, health, numbers and logs.
Values never become part of the SQL. More in [servers](docs-servers.md).

```lakerek
thing customer has id as number or 0, name as text, city as text

open_database setting("DATABASE", "shop.db")
health_pages

when get "/customers" text city return db_read(customer, "where city = ? order by name", city)

serve 8080
```

**People sign in with the account they have.** Microsoft Entra, Google, Okta, Keycloak and others that speak OpenID Connect.

```lakerek
sign_in_with "https://login.example.com", "stock-app"

when post "/stock/count" text item, number how_many
  must_be "stock, admin"
  log "{signed_in()} counted {how_many} of {item}"
  return "thanks"
end when

serve 8080
```

**It runs where your other programs run.** `lakerek ship shop.lak` makes the files for Docker, Kubernetes, Amazon and Azure.
More in [clouds](docs-clouds.md).

**Tests that say how much they tested.** `lakerek test shop.lak --cover --need 80` stops a build that's below 80%.
A test can stand in for other people's servers, the clock, and who's signed in.

```lakerek
function rupees_for dollars as number gives number = return dollars * dig_number(fetch("https://rates.example.com/usd"), "rate")

test "with a stand-in for the bank"
  pretend "https://rates.example.com", '{"rate": 80}'
  expect rupees_for(5) = 400
end test
```

**You can see what a program touches.** `lakerek audit shop.lak` lists it, with every package inside, and `--sbom parts.json`
writes that list for other tools. An `allow` line keeps it that way.

**It works with what you have.** `lakerek library prices.lak` makes your functions work from C, C++, C#, Rust, Java, JavaScript, TypeScript
and Python, and a Lakerek program can use C, C++, Rust, Python and JavaScript files. Moving code over is in
[moving to Lakerek](docs-moving-to-lakerek.md), and editors are in [editors](docs-editors.md).

**It's quick enough.** Close to well-written Rust for plain sums, 1.5 to 3 times slower for programs full of small calls, things
and text. Real numbers are in [speed](docs-speed.md).

**No Lakerek needed where it runs.** You get one program file. The computer that builds it needs Lakerek and Rust, and the
computer that runs it needs neither. `lakerek ship` also gives you the Rust that Lakerek made, in one file called `app.rs`.

**A licence companies know.** Lakerek is under Apache 2.0 with the LLVM exception. You can use it, change it and sell what you make with it for free.
Your programs are your own, and you don't have to put Lakerek's licence in them.

## What new features can't fix

Read this part before you decide. More words in the language wouldn't change any of it.

- **It's new.** Version 3 came out in the last days of 2026. No big company has run it for years, so some problems haven't been met yet.
- **Few people know it.** You won't find someone who has used it for five years. It reads like English, so a person who can
  program can follow it on the first day, but there's no big website full of answers when they're stuck.
- **It's hard to hire for.** Nobody has it on their CV, and some people won't want a job in a language only you use.
- **There's no paid support.** Nobody has promised to pick up the phone at night, or to fix a problem by Friday.
- **One person makes it.** If they stop, you're on your own with the source.
- **There are few packages.** Python and Java have one for nearly everything. Here you often write it, or call code in another language.
- **Nobody from outside has checked its safety.** The parts for signing in, private lines to a database and signing for clouds are written in
  Lakerek itself, and tested, but no security company has gone through them.
- **The clouds were tried with stand-ins only.** No real Amazon, Azure or Bedrock account was used. [Clouds](docs-clouds.md) says exactly what was.
- **It has no certificates.** If your work needs a tool with papers, like in medicine or planes, this isn't it.

## When it fits, and when it doesn't

| It can fit | Pick something else |
|---|---|
| a small tool for your own people | the one system the whole company stands on |
| a report that runs every night | something that has to be there in ten years, with nobody watching it |
| one small service beside the old ones | card payments, health records, anything with an inspector |
| rules that people who don't program have to read | a team of fifty that starts on Monday |
| learning to program at work | something that needs many ready-made packages |

## Where to start

1. **Show the licence to whoever checks those at your company.** It's Apache 2.0 with the LLVM exception, a kind most companies know already.
2. **A small tool inside the company.** Something people do by hand in a spreadsheet each week. If it breaks, they do it by hand once more.
   `examples/night_report.lak` is a report that reads sales and says who still owes money.
3. **Give it tests, and a build server that runs them.** [Tests and safety](docs-tests-and-safety.md) has a file to copy.
4. **One service beside the old ones.** It has its own database, and the others talk to it over the web. `examples/orders_server.lak` is
   one like that. If you don't like it after a few months, you can write that one part again in another language, and nothing else changes.
5. **Then look back.** Was it quicker to write? Could others change it? What was missing? Only then think about something bigger.

Keep a way out at every step: your data stays in PostgreSQL or in plain files, your API is described in `/openapi.json` for any other
program, and `lakerek ship` gives you the Rust.
