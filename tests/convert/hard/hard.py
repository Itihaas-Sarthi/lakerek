# Every line marked HARD can't be turned into Lakerek safely, so a person has to look at it
import re
import threading


def add(a, b):
    return a + b


found = re.findall(r"\d+", "a1b22")  # HARD
sums = {"add": add}  # HARD
thread = threading.Thread(target=add)  # HARD
mixed = [1, "two", None]  # HARD
print(add(1, 2))


def numbers():  # HARD
    n = 0
    while True:
        yield n
        n += 1


names = ["Ana", "Ben"]
print(sorted(names, key=lambda n: (len(n), n)))
square = lambda x: x * x
print(square(4))
print("%s is %d" % ("Ana", 7))
