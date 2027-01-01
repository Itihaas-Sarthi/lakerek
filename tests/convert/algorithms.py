# sorting, searching and prime numbers
import math


def is_prime(n):
    if n < 2:
        return False
    for d in range(2, int(math.sqrt(n)) + 1):
        if n % d == 0:
            return False
    return True


def sieve(limit):
    flags = [True] * (limit + 1)
    flags[0] = False
    flags[1] = False
    i = 2
    while i * i <= limit:
        if flags[i]:
            for j in range(i * i, limit + 1, i):
                flags[j] = False
        i += 1
    return [n for n in range(limit + 1) if flags[n]]


def bubble_sort(items):
    items = items[:]
    n = len(items)
    for i in range(n):
        swapped = False
        for j in range(0, n - i - 1):
            if items[j] > items[j + 1]:
                items[j], items[j + 1] = items[j + 1], items[j]
                swapped = True
        if not swapped:
            break
    return items


def quick_sort(items):
    if len(items) <= 1:
        return items
    pivot = items[len(items) // 2]
    left = [x for x in items if x < pivot]
    middle = [x for x in items if x == pivot]
    right = [x for x in items if x > pivot]
    return quick_sort(left) + middle + quick_sort(right)


def binary_search(items, target):
    low, high = 0, len(items) - 1
    while low <= high:
        mid = (low + high) // 2
        if items[mid] == target:
            return mid
        elif items[mid] < target:
            low = mid + 1
        else:
            high = mid - 1
    return -1


def gcd(a, b):
    while b:
        a, b = b, a % b
    return a


def fibonacci(n):
    a, b = 0, 1
    result = []
    for _ in range(n):
        result.append(a)
        a, b = b, a + b
    return result


numbers = [29, 3, 17, 8, 42, 11, 3, 25]
print("Primes to 50:", sieve(50))
print("97 is prime:", is_prime(97))
print("91 is prime:", is_prime(91))
print("Bubble:", bubble_sort(numbers))
print("Quick:", quick_sort(numbers))
ordered = sorted(numbers)
print("42 is at", binary_search(ordered, 42))
print("5 is at", binary_search(ordered, 5))
print("gcd:", gcd(84, 36))
print("Fibonacci:", fibonacci(12))
print("Squares:", [n * n for n in range(1, 8)])
print("Backwards:", numbers[::-1])
print("Middle:", numbers[2:5], numbers[-2:], numbers[:3])
print("-7 mod 3 is", -7 % 3, "and -7 // 3 is", -7 // 3)
evens = 0
for n in numbers:
    if n % 2 == 0:
        evens += 1
print("Evens:", evens, "Sum:", sum(numbers), "Biggest:", max(numbers))
print("Average: %.2f" % (sum(numbers) / len(numbers)))
