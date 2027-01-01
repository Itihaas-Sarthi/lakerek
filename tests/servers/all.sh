#!/usr/bin/env bash
# Servers and clouds, against stand-ins on this computer. Needs node. DB=postgres://... tests a real PostgreSQL too
cd "$(dirname "$0")"; LAK=${LAK:-$(pwd)/../../lakerek}; [ -f "$LAK.exe" ] && LAK=$LAK.exe
export LAKEREK_NO_OPEN=1 LAKEREK_ADDRESS=127.0.0.1; bad=0
# the stand-ins come from Amazon's and Microsoft's own packages, kept in the folder TOOLS
TOOLS=${TOOLS:-$(mktemp -d)}; [ -d "$TOOLS/node_modules" ] || (cd "$TOOLS" && npm init -y && npm i --no-audit --no-fund --silent @smithy/signature-v4 @aws-crypto/sha256-js azurite) > /dev/null 2>&1
W="$TOOLS/run-$$"; mkdir -p "$W"; cp ./* "$W"; cd "$W" || exit 1
exe() { "$LAK" build "$1.lak" > "$1.build" 2>&1 || { cat "$1.build"; echo "::error title=$1 ($(uname -s))::it doesn't build"; }; [ -f "$1.exe" ] && echo "./$1.exe" || echo "./$1"; }
say() { if [ "$2" = 0 ]; then echo "ok    $1"; else bad=1; echo "WRONG $1"; tail -40 "$3"; echo "::error title=$1 ($(uname -s))::$(tail -40 "$3" | cut -c1-300 | awk 'BEGIN{ORS="%0A"}{gsub(/%/,"%25");print}')"; fi; }
for p in shop_server amazon azure lambda postgres; do exe $p > "$p.name" & done; wait
E=$(tail -1 shop_server.name)
DB="$W/shop.db" node shop_server.mjs "$E" > r1 2>&1; say "server with SQLite" $? r1
if [ -n "$DB" ]; then node shop_server.mjs "$E" > r2 2>&1; say "server with PostgreSQL" $? r2
  "$(tail -1 postgres.name)" > r3 2>&1; say "PostgreSQL words" $? r3; fi
node lambda.mjs "$(tail -1 lambda.name)" > r4 2>&1; say "Amazon Lambda" $? r4
# Amazon: S3, SQS, Secrets Manager and Bedrock, with four ways of saying who the program is
head -c 100000 /dev/urandom > in.bin; node amazon.mjs > amazon.txt 2>&1 & for i in $(seq 1 40); do curl -s -o /dev/null http://127.0.0.1:4990/creds && break; sleep .25; done
A=$(tail -1 amazon.name); export AWS_ENDPOINT_URL=http://127.0.0.1:4990 AWS_REGION=eu-west-1 QUEUE=http://127.0.0.1:4990/1/orders AWS_EC2_METADATA_DISABLED=true
good() { tail -2 "$1" | grep -q 'please / You are kind / 4096' && cmp -s in.bin out.bin && grep -q '^then \[\]$' "$1"; }
AWS_ACCESS_KEY_ID=AKTEST AWS_SECRET_ACCESS_KEY=sec/ret+key "$A" > a1 2>&1; good a1; say "Amazon with keys" $? a1
printf k8s-token > tok; AWS_ROLE_ARN=arn:aws:iam::1:role/shop AWS_WEB_IDENTITY_TOKEN_FILE=tok "$A" > a2 2>&1; good a2; say "Amazon with a Kubernetes account" $? a2
AWS_CONTAINER_CREDENTIALS_FULL_URI=http://127.0.0.1:4990/creds AWS_CONTAINER_AUTHORIZATION_TOKEN=ecs-pass "$A" > a3 2>&1; good a3; say "Amazon with a container's role" $? a3
printf '[default]\naws_access_key_id = WRONG\naws_secret_access_key = x\n[shop]\naws_access_key_id = AKTEST\naws_secret_access_key = sec/ret+key\n' > creds; AWS_BEARER_TOKEN_BEDROCK=bedrock-key AWS_PROFILE=shop AWS_SHARED_CREDENTIALS_FILE=creds AWS_CONFIG_FILE=none "$A" > a4 2>&1; good a4; say "Amazon with a profile and a Bedrock key" $? a4
curl -s http://127.0.0.1:4990/end > end.txt; grep -q "bad 0$" end.txt; say "every signature is right" $? end.txt
# Azure Storage, on Microsoft's own stand-in with the key it publishes for it
export AZURE_STORAGE_KEY='Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==' AZURE_STORAGE_BLOB_ENDPOINT=http://127.0.0.1:4991/devstoreaccount1 AZURE_STORAGE_QUEUE_ENDPOINT=http://127.0.0.1:4992/devstoreaccount1
node ../node_modules/azurite/dist/src/blob/main.js --silent --inMemoryPersistence --blobPort 4991 --skipApiVersionCheck > z1 2>&1 & B=$!
node ../node_modules/azurite/dist/src/queue/main.js --silent --inMemoryPersistence --queuePort 4992 --skipApiVersionCheck > z2 2>&1 & Q=$!
for i in $(seq 1 60); do curl -s -o /dev/null http://127.0.0.1:4991/ && curl -s -o /dev/null http://127.0.0.1:4992/ && break; sleep .5; done
rm -f out.bin; node azure.mjs > z3 2>&1; "$(tail -1 azure.name)" >> z3 2>&1; cmp -s in.bin out.bin && grep -q '^then \[\]$' z3 && grep -q '^job job <1> & more$' z3; say "Azure files and queues" $? z3
kill $B $Q; exit $bad
