# counts words and letters in a text
from collections import Counter, defaultdict

TEXT = """The quick brown fox jumps over the lazy dog.
The dog sleeps, and the fox runs away!
A quick look: is the dog awake?"""


def clean(word):
    return word.strip().lower().replace(".", "").replace(",", "").replace("!", "").replace("?", "").replace(":", "")


def count_words(text):
    counts = {}
    for word in text.split():
        word = clean(word)
        if not word:
            continue
        counts[word] = counts.get(word, 0) + 1
    return counts


def is_palindrome(text):
    letters = [c for c in text.lower() if c.isalpha()]
    return letters == letters[::-1]


counts = count_words(TEXT)
print("Different words:", len(counts))
for word, n in sorted(counts.items(), key=lambda pair: (-pair[1], pair[0]))[:5]:
    print(f"{word:>8} {'*' * n} {n}")

by_length = defaultdict(list)
for word in counts:
    by_length[len(word)].append(word)
for length in sorted(by_length):
    print(length, "letters:", ", ".join(sorted(by_length[length])))

vowels = 0
for ch in TEXT.lower():
    if ch in "aeiou":
        vowels += 1
print("Vowels:", vowels)

lines = TEXT.split("\n")
for i, line in enumerate(lines, start=1):
    print(f"{i}: {line[:20]}... ({len(line)})")

longest = max(counts, key=len)
print("Longest:", longest, longest.upper(), longest.title())
for text in ["Never odd or even", "Hello"]:
    print(text, "->", "yes" if is_palindrome(text) else "no")
print("fox" in counts, "cat" in counts, "cat" not in counts)
print("-".join(reversed("abc")), "a,b,c".split(","))
