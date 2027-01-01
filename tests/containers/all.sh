#!/usr/bin/env bash
# lakerek ship, for real: Docker, compose with a database, a Kubernetes cluster (kind), and the checkers of Amazon and Azure
cd "$(dirname "$0")"; HERE=$(pwd); LAK=${LAK:-$HERE/../../lakerek}; W=$(mktemp -d); cp -r ./*.lak pages "$W"; cd "$W" || exit 1; bad=0
say() { if [ "$2" = 0 ]; then echo "ok    $1"; else bad=1; echo "WRONG $1"; tail -30 "$3"; echo "::error title=$1::$(tail -30 "$3" | cut -c1-300 | awk 'BEGIN{ORS="%0A"}{gsub(/%/,"%25");print}')"; fi; }
up() { for i in $(seq 1 60); do curl -fsS "$1" > "$2" 2>&1 && return 0; sleep 1; done; return 1; }
for f in tiny notes orders night; do "$LAK" ship $f.lak > $f.txt 2>&1; say "ship $f" $? $f.txt; done
for f in tiny notes orders night; do (docker build -q -t $f $f-ship > $f.build 2>&1; echo $? > $f.code) & done; wait
for f in tiny notes orders night; do say "docker build $f ($(docker image inspect -f '{{.Size}}' $f 2>/dev/null) bytes)" "$(cat $f.code)" $f.build; done
docker run -d --name tiny -p 8080:8080 --read-only --tmpfs /tmp tiny > run.txt 2>&1; up http://127.0.0.1:8080/health h.txt; say "docker run tiny" $? run.txt
curl -s "http://127.0.0.1:8080/hi?name=Asha" > hi.txt; grep -q "hello Asha" hi.txt; say "it answers" $? hi.txt
docker exec tiny id -u > id.txt; grep -q 10001 id.txt; say "it isn't root" $? id.txt
docker stop -t 20 tiny > /dev/null; docker inspect -f '{{.State.ExitCode}}' tiny > stop.txt; grep -qx 0 stop.txt; say "it stops cleanly" $? stop.txt
docker run --rm night > night.out 2>&1; grep -q "12 numbers" night.out; say "a job runs and ends" $? night.out
# saved values stay when the container is thrown away, and its own files come along
(cd notes-ship && docker compose up -d > ../n1.txt 2>&1); up http://127.0.0.1:9000/health h.txt; curl -s -X POST -d words=one http://127.0.0.1:9000/notes > /dev/null; curl -s -X POST -d words=two http://127.0.0.1:9000/notes > n2.txt
(cd notes-ship && docker compose down >> ../n1.txt 2>&1 && docker compose up -d >> ../n1.txt 2>&1); up http://127.0.0.1:9000/health h.txt; curl -s -X POST -d words=three http://127.0.0.1:9000/notes >> n2.txt; curl -s http://127.0.0.1:9000/hello.txt >> n2.txt
(cd notes-ship && docker compose logs --tail 5 >> ../n2.txt 2>&1; docker compose down > /dev/null 2>&1); head -c 2 n2.txt | grep -q 2 && grep -q 3 n2.txt && grep -q "hello from a file" n2.txt; say "compose: saved values and files stay" $? n2.txt
# a real PostgreSQL beside it
echo DB_PASSWORD=onlyForThisTest1 > orders-ship/.env; (cd orders-ship && docker compose up -d > ../o1.txt 2>&1); up http://127.0.0.1:8081/health h.txt; curl -s -X POST -H 'content-type: application/json' -d '{"id":0,"name":"mug","price":199}' http://127.0.0.1:8081/orders > o2.txt; curl -s http://127.0.0.1:8081/orders >> o2.txt
(cd orders-ship && docker compose logs app --tail 10 >> ../o2.txt 2>&1; docker compose down > /dev/null 2>&1); grep -q '"name": *"mug"' o2.txt; say "compose: with PostgreSQL" $? o2.txt
# Kubernetes: two copies, a visitor all the time, and a new version in the middle. Nobody may get a mistake
kind create cluster --name lak > k0.txt 2>&1; say "a cluster" $? k0.txt
docker tag tiny tiny:2; kind load docker-image tiny:latest tiny:2 night:latest --name lak > k1.txt 2>&1
kubectl apply -f tiny-ship/kubernetes.yaml > k2.txt 2>&1 && kubectl rollout status deployment/tiny --timeout 120s >> k2.txt 2>&1; c=$?; kubectl describe pods >> k2.txt 2>&1; say "kubernetes: 2 copies up" $c k2.txt
kubectl run asker --image=tiny:latest --image-pull-policy=IfNotPresent --restart=Never --command -- sh -c 'n=0; bad=0; e=$(($(date +%s)+45)); while [ $(date +%s) -lt $e ]; do curl -fsS -m 5 http://tiny/hi?name=k > /dev/null || bad=$((bad+1)); n=$((n+1)); done; echo "asked $n, $bad went wrong"' > k3.txt 2>&1
kubectl wait --for=condition=Ready pod/asker --timeout 60s >> k3.txt 2>&1; sleep 3; kubectl set image deployment/tiny app=tiny:2 >> k3.txt 2>&1; kubectl rollout status deployment/tiny --timeout 120s >> k3.txt 2>&1
kubectl wait --for=jsonpath='{.status.phase}'=Succeeded pod/asker --timeout 90s >> k3.txt 2>&1; kubectl logs asker >> k3.txt 2>&1; tail -1 k3.txt; grep -q ", 0 went wrong" k3.txt; say "kubernetes: a new version, and nobody noticed" $? k3.txt
kubectl apply -f night-ship/kubernetes.yaml > k4.txt 2>&1; kubectl wait --for=condition=complete job/night --timeout 60s >> k4.txt 2>&1; kubectl logs job/night >> k4.txt 2>&1; grep -q "12 numbers" k4.txt; say "kubernetes: a job" $? k4.txt
for f in notes orders; do kubectl apply --dry-run=server -f $f-ship/kubernetes.yaml > k5.txt 2>&1; say "kubernetes takes $f" $? k5.txt; done
kind delete cluster --name lak > /dev/null 2>&1
# the checkers of Amazon and Azure themselves
pip install -q cfn-lint > pip.txt 2>&1; cfn-lint tiny-ship/aws-*.yaml notes-ship/aws-*.yaml orders-ship/aws-*.yaml > cfn.txt 2>&1; say "Amazon's checker" $? cfn.txt
for f in tiny notes orders; do az bicep build --file $f-ship/azure.bicep --stdout > bicep.json 2> bicep.txt; c=$?; grep -i "error" bicep.txt && c=1; say "Azure's checker: $f" $c bicep.txt; done
exit $bad
