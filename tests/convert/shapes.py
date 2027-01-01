# shapes that share a base class, and a stack machine
from abc import ABC, abstractmethod
import math


class Shape(ABC):
    def __init__(self, label):
        self.label = label

    @abstractmethod
    def area(self):
        pass

    def describe(self):
        return f"{self.label} with area {self.area():.2f}"


class Circle(Shape):
    def __init__(self, radius):
        super().__init__("Circle")
        self.radius = radius

    def area(self):
        return math.pi * self.radius ** 2


class Box(Shape):
    def __init__(self, width, height):
        super().__init__("Box")
        self.width = width
        self.height = height

    def area(self):
        return self.width * self.height


class Stack:
    def __init__(self):
        self.items = []

    def push(self, item):
        self.items.append(item)

    def pop(self):
        if not self.items:
            raise IndexError("the stack is empty")
        return self.items.pop()

    def __len__(self):
        return len(self.items)


def calculate(text):
    """Works out sums like 3 4 + 2 *"""
    stack = Stack()
    for part in text.split():
        if part in ("+", "-", "*", "/"):
            b = stack.pop()
            a = stack.pop()
            if part == "+":
                stack.push(a + b)
            elif part == "-":
                stack.push(a - b)
            elif part == "*":
                stack.push(a * b)
            else:
                stack.push(a / b)
        else:
            stack.push(float(part))
    return stack.pop()


shapes = [Circle(2), Box(3, 4.5), Circle(0.5)]
for shape in shapes:
    print(shape.describe())
total = sum(s.area() for s in shapes)
print(f"All together: {total:.3f}")
largest = max(shapes, key=lambda s: s.area())
print("Largest:", largest.label)

for sum_text in ["3 4 + 2 *", "10 4 / 1 -", "1 +"]:
    try:
        print(sum_text, "=", calculate(sum_text))
    except IndexError as problem:
        print(sum_text, "doesn't work:", problem)

s = Stack()
for i in range(5):  # squares
    s.push(i * i / 2)
print(len(s), s.pop(), s.pop(), len(s))
temperature = -4.5
print(temperature, abs(temperature), 7 / 2, 8 / 2, 2 ** 10, 9 // 2)
