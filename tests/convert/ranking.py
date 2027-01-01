# a ranking with two keys: the most first, and the same ones from a to z
animals = "dog cat bird cat dog bird ant cow cow cow ant eel".split()
counts = {}
for a in animals:
    counts[a] = counts.get(a, 0) + 1
for name, n in sorted(counts.items(), key=lambda p: (-p[1], p[0])):
    print(name, n)

players = [{"name": "Zoe", "points": 5}, {"name": "Ana", "points": 5}, {"name": "Ben", "points": 9}, {"name": "Cy", "points": 2}, {"name": "Bo", "points": 5}]
for p in sorted(players, key=lambda p: (-p["points"], p["name"])):
    print(p["name"], p["points"])
for p in sorted(players, key=lambda p: -p["points"]):
    print(p["name"], p["points"])
players.sort(key=lambda p: p["points"], reverse=True)
print([p["name"] for p in players])
