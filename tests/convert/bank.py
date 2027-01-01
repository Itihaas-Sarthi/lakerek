class NotEnough(Exception):
    """There isn't enough money for this."""


class Account:
    """One person's money."""

    def __init__(self, owner, balance=0):
        self.owner = owner
        self.balance = balance
        self.history = []

    def deposit(self, amount):
        if amount <= 0:
            raise ValueError("The amount has to be more than 0")
        self.balance += amount
        self.history.append(f"+{amount}")

    def withdraw(self, amount):
        if amount > self.balance:
            raise NotEnough(f"{self.owner} only has {self.balance}")
        self.balance -= amount
        self.history.append(f"-{amount}")

    def describe(self):
        return f"{self.owner}: {self.balance}"

    def __str__(self):
        return self.describe()


class Savings(Account):
    def __init__(self, owner, balance=0, rate=5):
        super().__init__(owner, balance)
        self.rate = rate

    def add_interest(self):
        interest = self.balance * self.rate // 100
        self.deposit(interest)
        return interest

    def describe(self):
        return f"{self.owner} (savings): {self.balance}"


def transfer(source, target, amount):
    source.withdraw(amount)
    target.deposit(amount)
    print(f"Moved {amount} from {source.owner} to {target.owner}")


sam = Account("Sam", 100)
mia = Savings("Mia", 1000, rate=3)

sam.deposit(50)
transfer(mia, sam, 200)
print(sam)
print(mia)
print("Interest:", mia.add_interest())

try:
    sam.withdraw(9999)
except NotEnough as e:
    print("No:", e)

try:
    sam.deposit(-5)
except ValueError as e:
    print("No:", e)
finally:
    print("Checked.")

accounts = [sam, mia]
total = 0
for account in accounts:
    print(account)
    total += account.balance
    for step in account.history:
        print("  ", step)
print("Total:", total)
richest = accounts[0]
for account in accounts[1:]:
    if account.balance > richest.balance:
        richest = account
print("Richest:", richest.owner)
