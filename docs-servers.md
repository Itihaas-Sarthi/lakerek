# Servers for work

The README has the start of [web APIs](README.md#web-apis): `when get`, `when post`, `refuse` and `serve`. This page is about the
rest a server at work needs. `examples/orders_server.lak` has nearly all of it in one program.

## A database

```lakerek
thing customer has id as number or 0, name as text, city as text, owes as number or 0

open_database setting("DATABASE", "shop.db")

when post "/customers" new as customer
  new.id = db_add(new)
  return new
end when

when get "/customers" text city
  return db_read(customer, "where city = ? order by name", city)
end when

serve 8080
```

- `"shop.db"` is a file, with SQLite. It's fine for one computer, and there's nothing to set up.
- `"postgres://sam:secret@db.example.com/shop"` is PostgreSQL. The words in the program stay the same. There's nothing to install:
  Lakerek speaks to it directly.
- Put the address in a [setting](README.md#for-work-what-companies-ask-for), never in the program. In `settings.txt` beside it:
  `DATABASE = postgres://sam:secret@db.example.com/shop`.
- The line to a PostgreSQL on another computer is always private (TLS), and the name on its certificate is checked. For a certificate of your own,
  put `?sslrootcert=our-ca.pem` at the end. `?sslmode=disable` turns the private line off, only for a network you trust.
- Each thing gets a table with its own name, made the first time you use it. A new part of a thing gets a new column.
- Values go in with a `?`. Putting them into the words with `+` or `{ }` is refused.

### Changing a database that's already in use

New tables and new columns make themselves. For everything else, write a step:

```lakerek
thing customer has id as number or 0, name as text, city as text

open_database "shop.db"
print(length(db_read(customer)), "customers")

db_step "2027-01 find by city", "create index by_city on customer (city)"
db_step "2027-02 no empty cities", "update customer set city = 'Pune' where city = ''"
```

Each step runs once on every database, in this order, and never again. If a step fails, none of it happened and the program stops.
Leave old steps as they are, and add new ones below: Lakerek stops when a step that's done has other words in it now.
The line that reads `customer` comes first, because a new database has no such table before that.

### Who changed what

```lakerek
thing price has id as number or 0, item as text, rupees as number

open_database "prices.db"
keep_history

first = db_add(price(0, "mug", 350))
one = db_read(price, "where id = ?", first)[1]
one.rupees = 399
db_change(one)
print(db_text("select was || ' became ' || now from history order by id desc limit 1"))
```

`keep_history` writes every `db_add`, `db_change` and `db_remove` in a table called `history`: when, who was signed in, what
happened, how it was and how it is. The change and its line in the history belong together: both happen, or neither. SQL you write
yourself with `db_run` isn't in it.

## Signing in

Your people already have an account at Google, Microsoft, Okta or Keycloak. They sign in there, and the page sends the token it got along
with every question, as `Authorization: Bearer ...`. Your server only has to check it:

```lakerek
sign_in_with setting("SIGN_IN", "https://accounts.google.com"), setting("APP_ID", "my-app")

when get "/me" return "Hello {signed_in()}, your name is {signed_in("name")}"

when delete "/orders/:id" id as number
  must_be "admin, manager"
  return "gone"
end when

serve 8080
```

| line | what it does |
|---|---|
| `sign_in_with "https://...", "my-app"` | tokens from this service are fine, when they're for this app. Write it twice for two services |
| `signed_in()` | who it is: their email, or their name there. Nobody signed in? They get 401 |
| `signed_in("name")` | one thing the token says about them |
| `must_be "admin, manager"` | one of these is enough. Everyone else gets 403 |

The address is the one your service calls its *issuer*:

| service | address |
|---|---|
| Google | `https://accounts.google.com` |
| Microsoft Entra | `https://login.microsoftonline.com/your-tenant-id/v2.0` |
| Keycloak | `https://keycloak.example.com/realms/your-realm` |
| Okta | `https://your-company.okta.com`, or that with `/oauth2/default` |

- `must_be` looks at the roles, groups, permissions and scopes in the token. Google puts none of those in, so keep your own list there.
- Checked every time: the mark (RS256 or ES256), who made the token, which app it's for, and when it ends. The service's public keys are read by
  themselves, and read again when they change.
- This was tested with a sign-in service made for the tests, with real keys. It wasn't tried with an account at each of the services above.
- Lakerek checks tokens. It doesn't make the page where people type their password: that's the service's own page.

### Tokens of your own

No company account? Make the tokens yourself. `examples/todo_api.lak` does it, with passwords that are locked.

```lakerek
sign_in_key setting("SIGN_KEY")

when post "/sign-in" text name, text password
  limit 5, 60
  if not unlocks(password, load("password.txt")), refuse 401 "That's not right."
  return make_token(name, "admin", 60)
end when

when get "/me" return signed_in()

serve 8080
```

`make_token("asha", "admin, stock", 60)` works for 60 minutes. The key needs 32 letters or more: `print(secret(40))` makes one.
Everyone with that key can make tokens, so keep it in a setting. A token can't be taken back before it ends, so don't make it last for weeks.

## Is it well? Numbers and logs

```lakerek
health_pages setting("METRICS_KEY", "")
log_as "json"
log_visits

when post "/orders" text item
  count_up "orders_taken"
  measure "waiting_orders", 12
  log "an order for {item}"
  return "thanks, this is visit {request_id()}"
end when

serve 8080
```

- `/health` answers `{"status":"ok"}`, or 503 when the database doesn't answer or the server is stopping. Kubernetes and the clouds ask it.
- `/metrics` has the numbers the way Prometheus reads them, and Grafana, Datadog and others with it: how many visits for each
  route, how long they took, and your own from `count_up` (only goes up) and `measure` (goes up and down).
- With a key, `/metrics` only answers `Authorization: Bearer the-key`. Without one, everyone who can reach the server can read it.
- `log_as "json"` writes one JSON object on each line, for programs that collect logs. `log_visits` adds a line for each visit.
- Every visit has a number, `request_id()`. It's in the answer too, as `X-Request-Id`, and in the log. When another server sends one along, that one is used.

## Many visitors at once

A route that only looks things up runs beside the others, on every core. Lakerek works that out by itself when it builds the program:

- A route that reads the database, does sums, or opens a web address with `fetch` runs beside the others.
- A route that changes a variable, a file or the database takes its turn, one at a time. So two visitors never change a list at
  the same moment, and you never need a lock.
- Something you keep in a variable is only in this copy of the server. When you want more copies, keep it in PostgreSQL.

What's there to keep a server safe from one busy visitor: `limit 5, 60` in a route (5 tries in 60 seconds), at most 100 open lines from one address,
and at most 500 in all. Behind a front door, like the ones clouds have, see [the settings](docs-clouds.md#settings).

## Stopping

Press Ctrl+C, or let the system ask it to stop. No new visitors come in, and the ones inside get their answer first, for up to 10 seconds.
A second Ctrl+C stops it right away. In a cloud it goes on answering for 5 more seconds first, so nobody meets a closed door while the
cloud sends visitors to another copy.

## Tests without a server

`visit` asks a route without starting anything, and stand-ins take the place of everything outside:

```lakerek
thing payment has id as number or 0, who as text, amount as number

open_database "payments.db"

when post "/pay" number amount
  who = signed_in()
  answer = send("https://bank.example.com/pay", {who: who, amount: amount})
  db_add(payment(0, who, amount))
  return "paid on {today()}: {answer}"
end when

serve 8080

test "paying"
  pretend_sign_in "asha@example.com", "buyer"
  pretend_time "2027-01-31 09:00"
  pretend "https://bank.example.com/", "ok"
  expect visit("/pay", {amount: 250}) = "paid on 2027-01-31: ok"
  expect asked("https://bank.example.com/")[1] contains "250"
  expect db_number("select sum(amount) from payment") = 250
end test

test "the bank is closed"
  pretend_sign_in "asha@example.com", "buyer"
  pretend_problem "https://bank.example.com/", "503"
  expect visit("/pay", {amount: 250}) contains "problem"
  expect length(db_read(payment)) = 0
end test
```

- Every test gets an empty database of its own, never the real one. That's SQLite. Set `LAKEREK_TEST_DB=postgres://...` when you run the
  tests to use a corner of a real PostgreSQL. That corner (`lakerek_test`) is emptied for each test.
- A test starts with the values at the top of the program, but doesn't run its other lines. So write `keep_history` or a `db_step` in the test too, when the test is about that.
- After the first `pretend` in a test, no address outside is reached by accident: one without a stand-in fails.

More in [tests and safety](docs-tests-and-safety.md). To put the server somewhere, see [clouds](docs-clouds.md).
