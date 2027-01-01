# Clouds: Docker, Kubernetes, Amazon and Azure

`lakerek publish` puts a small server on Cloudflare for free, and [the README](README.md#put-it-online) has that part. This page is
for a server that lives where a company keeps its other programs, and for the words that use what a cloud has.

## What was tried, and what wasn't

Read this first.

- **Never tried with a real Amazon, Azure or Bedrock account.** Everything here about them was checked against stand-ins on one computer:
  the signatures with Amazon's own signing library, Azure's files and queues with Azurite (Microsoft's own stand-in), and the templates for Amazon with
  Amazon's own checker, cfn-lint. Nobody has put a program online with these templates yet.
- **No test at all yet:** Azure's Key Vault, signing in at Azure without a key (a managed identity, `az login`), and `azure_ai`.
- `tests/containers/all.sh` builds four small programs with Docker, runs one with a PostgreSQL beside it, and changes the version of one on a small
  Kubernetes cluster while visitors keep coming. Run it if you have Docker and `kind`.

So try it with a small program and an account with a spending limit first, and look at what it made before you trust it with anything.

## lakerek ship

```
lakerek ship shop.lak
```

This makes a folder `shop-ship`. It sends nothing anywhere, and it costs nothing.

| file | what it's for |
|---|---|
| `READ ME.md` | the settings your program needs, and the commands, one by one |
| `Dockerfile` | builds the program and puts it in a small Linux. It doesn't run as root |
| `compose.yaml` | the program on your own computer, with a PostgreSQL beside it when it needs one |
| `kubernetes.yaml` | two copies, up to ten when it's busy, or one when it keeps something of its own |
| `aws-lambda.yaml`, `aws-ecs.yaml` | Amazon: only on while somebody uses it, or always on. Servers only |
| `azure.bicep` | Azure Container Apps. Servers only |
| `app.rs`, `files` | the Rust that Lakerek made from your program, and the files it uses |

Lakerek reads your program to see what it needs. Run it again after you change the program: it writes the files anew.

**One copy or many?** A server that keeps something in a variable, a `saved` value or a database file can only run as one copy, because
each copy would have its own. `ship` sees that, sets it to one, and says why. Keep it in PostgreSQL and it can run as many.

**Two things to do yourself:**

- Write the database setting without a ready-made value, like `open_database setting("DB")`. Then it's on the list of settings to fill in, and the templates ask for
  it. With a ready-made one, like `setting("DB", "shop.db")`, the templates leave it out, and two copies would each look for a file of their own.
- Fill the settings in where the program runs. Files with `secret` or `.env` in their name are never copied into the folder, and `settings.txt` only when your
  program names it itself.

A small server that's ready for this:

```lakerek
thing shop_order has id as number or 0, item as text, price as number

open_database setting("DB")
health_pages

when get "/orders" return db_read(shop_order, "order by id")

when post "/orders" new as shop_order
  new.id = db_add(new)
  return new
end when

serve 8080
```

### Docker

```
cd shop-ship
docker compose up --build
```

It asks for the passwords in a file called `.env` next to it, like `DB_PASSWORD=...`. Then open http://localhost:8080/health.

### Kubernetes

Put the picture of the program where your cluster can get it, and change `image` in `kubernetes.yaml`. Then:

```
kubectl create secret generic shop --from-literal=DB=postgres://...
kubectl apply -f kubernetes.yaml
```

- `/health` says when a copy is ready. A copy that has to go finishes its visitors first.
- A program that comes to an end, like a report, becomes a job. For every night, put it in a CronJob, or let your cluster's own clock start it.
- It asks for very little: no root, no extra rights, and a disk that can't be changed.

A report has to keep what it makes somewhere else than on that disk: use `cloud_save`, like `examples/night_report.lak`.

## Settings

| setting | what it does |
|---|---|
| `LAKEREK_SERVER=everyone` | the server is open to everyone who can reach it, on the port in `PORT` if there is one. The Dockerfile sets it |
| `LAKEREK_PROXIES=1` | one front door stands before the server, so a visitor's real address is the last one the door wrote down. The templates set it. Two doors? Use 2 |
| `PORT` | which port, when `LAKEREK_SERVER` is set |

Don't set `LAKEREK_PROXIES` when there's no front door: then a visitor could write down any address they like, and get past `limit`.

## Files in a cloud

```lakerek
cloud_save "s3://my-bucket/reports/july.csv", "item,price"
print(cloud_load("s3://my-bucket/reports/july.csv"))
loop file in cloud_files("s3://my-bucket/reports/"), print(file)
cloud_put "mug.jpg", "s3://my-bucket/mug.jpg"
cloud_get "s3://my-bucket/mug.jpg", "copy.jpg"
cloud_delete "s3://my-bucket/reports/july.csv"
```

Amazon's addresses start with `s3://my-bucket/`, and Azure's with `azure://my-account/my-container/`. The words are the same. `cloud_save` and
`cloud_load` are for text, `cloud_put` and `cloud_get` for any file.

## Jobs that wait in line

One program puts a job in the line, and another one does it when it has time. With many copies, each job goes to one of them.

```lakerek
orders = setting("QUEUE")
queue_add orders, '{"id": 7}'

loop
  job = queue_next(orders)
  skip if job = ""
  print("working on", dig(job, "id"))
  queue_done
end loop
```

- `QUEUE` is the address of an Amazon SQS queue, or an Azure one: `https://my-account.queue.core.windows.net/orders`.
- `queue_next` waits up to 10 seconds, and gives back `""` when nothing came.
- A job without a `queue_done` comes back after 5 minutes for someone else. So a job can run twice: make sure that does no harm.

## Secrets

```lakerek
open_database cloud_secret("aws:shop/database")
print(cloud_secret("azure:my-vault/mail-password") is not empty)
```

The first is from Amazon's Secrets Manager, the second from an Azure Key Vault. They're kept for 5 minutes, so a new password is noticed by itself.

## AI models

```lakerek
print(bedrock("global.anthropic.claude-haiku-5-5", "Say hello in Hindi", "Answer with one line"))
print(azure_ai("my-model", "Say hello in Hindi"))
```

First the model, then the question, then how it should answer (you can leave that out). It gives back the words, or stops with a problem you can `try`.
For `azure_ai`, put the address of your models in `AZURE_OPENAI_ENDPOINT`. Each question costs money. A model can answer anything,
so check the answer before you use it: `examples/ask_bedrock.lak` does.

## Who the program is

There are no keys in the program. Lakerek looks for them in the places each cloud uses, in this order:

| | on your own computer | on a server |
|---|---|---|
| Amazon | `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`, a profile (`AWS_PROFILE`), or `aws login` | the role of the server, the container or the Kubernetes account |
| Azure | `az login` | the managed identity, or the Kubernetes account |

- Amazon also needs the region: `AWS_REGION=eu-west-1`.
- Bedrock can use a key of its own in `AWS_BEARER_TOKEN_BEDROCK`, and `azure_ai` one in `AZURE_OPENAI_API_KEY`.
- An Azure storage account that uses its key needs `AZURE_STORAGE_KEY`.
- The templates from `ship` make a role that can start the program and read its own settings. They don't let it use your files, queues or models: give it that yourself,
  and only for the ones it needs.

## Amazon Lambda

On Lambda a server is only on, and only costs money, while somebody asks for something. The same program works there without a
change. `aws-lambda.yaml` puts it there. Anything else that wakes it, like a job in a queue or a clock, goes to `/event`:

```lakerek
when get "/hello" text name return "Hello {name}!"

when post "/event"
  job = sent_text()
  if job = "", fail("there's nothing in it", "bad job")
  log "a job came in: {length(job)} letters"
  return "done"
end when

serve 8080
```

When that route fails, Amazon hears it and tries the job again. The address `aws-lambda.yaml` makes is open to everyone, so ask who they are with
`must_be` when it isn't for everyone. Then `/event` can be asked by everyone too, so don't let it do anything a stranger shouldn't.

## Taking it away again

These things cost money until you take them away: `aws cloudformation delete-stack --stack-name shop` on Amazon, and on Azure delete the resource group you
made for it.
