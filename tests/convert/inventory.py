"""A small shop's stock list."""

LOW = 5
TAX = 0.18

# everything on the shelves: name, price, how many
stock = [
    {"name": "Notebook", "price": 45.5, "left": 12},
    {"name": "Pen", "price": 10.0, "left": 3},
    {"name": "Lamp", "price": 799.0, "left": 0},
    {"name": "Bottle", "price": 250.5, "left": 7},
]


def find_item(name):
    """Gives back the place of an item, or -1."""
    for i, item in enumerate(stock):
        if item["name"].lower() == name.lower():
            return i
    return -1


def sell(name, count=1):
    place = find_item(name)
    if place == -1:
        print(f"We don't sell {name}.")
        return 0.0
    item = stock[place]
    if item["left"] < count:
        print(f"Only {item['left']} of {item['name']} left!")
        return 0.0
    item["left"] -= count
    return item["price"] * count * (1 + TAX)


def report():
    print("Item        Price  Left")
    print("-" * 24)
    for item in stock:
        flag = ""
        if item["left"] == 0:
            flag = " (sold out)"
        elif item["left"] < LOW:
            flag = " (low)"
        print(f"{item['name']:<10} {item['price']:>7.2f} {item['left']:>4}{flag}")


def total_value():
    total = 0
    for item in stock:
        total += item["price"] * item["left"]
    return total


if __name__ == "__main__":
    report()
    print()
    takings = 0.0
    orders = [("notebook", 2), ("Pen", 1), ("Lamp", 1), ("Kite", 4), ("bottle", 3)]
    for name, count in orders:
        money = sell(name, count)
        if money > 0:
            print(f"Sold {count} x {name} for {money:.2f}")
            takings += money
    print()
    report()
    print(f"\nTakings: {takings:,.2f}")
    print(f"Stock is worth {total_value():,.2f}")
    low = [item["name"] for item in stock if item["left"] < LOW]
    print("Order more:", ", ".join(low))
    names = sorted(item["name"] for item in stock)
    print(len(names), "items:", names[0], "to", names[-1])
    dearest = max(stock, key=lambda item: item["price"])
    print("Dearest:", dearest["name"])
