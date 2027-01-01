import json
import os

FILE = "todo-test.json"


def load_todos():
    if not os.path.exists(FILE):
        return []
    with open(FILE) as f:
        return json.load(f)


def save_todos(todos):
    with open(FILE, "w") as f:
        json.dump(todos, f)


def add(todos, title, urgent=False):
    todos.append({"title": title, "done": False, "urgent": urgent})
    save_todos(todos)


def finish(todos, title):
    for todo in todos:
        if todo["title"] == title:
            todo["done"] = True
            save_todos(todos)
            return True
    return False


def show(todos):
    for number, todo in enumerate(todos, 1):
        mark = "x" if todo["done"] else " "
        star = " !" if todo["urgent"] else ""
        print(f"{number}. [{mark}] {todo['title']}{star}")
    left = sum(1 for t in todos if not t["done"])
    print(f"{left} to do, {len(todos) - left} done")


if os.path.exists(FILE):
    os.remove(FILE)

todos = load_todos()
add(todos, "Buy milk")
add(todos, "Call the bank", urgent=True)
add(todos, "Water the plants")
show(todos)
print(finish(todos, "Buy milk"), finish(todos, "Fly to Mars"))
again = load_todos()
show(again)
urgent = [t for t in again if t["urgent"] and not t["done"]]
print("Urgent:", urgent[0]["title"])
os.remove(FILE)
