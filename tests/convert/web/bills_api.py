"""A small API for bills, the way Flask programs look."""
from flask import Flask, request, jsonify, abort

app = Flask(__name__)
bills = [
    {"id": 1, "customer": "Asha", "total": 250.5, "paid": False},
    {"id": 2, "customer": "Ben", "total": 80.0, "paid": True},
]


def total_of(which):
    return sum(b["total"] for b in which)


@app.route("/")
def home():
    return "<h1>Bills</h1>"


@app.route("/bills", methods=["GET"])
def all_bills():
    """All bills, or only the ones of one customer"""
    customer = request.args.get("customer", "")
    if customer:
        return jsonify([b for b in bills if b["customer"] == customer])
    return jsonify(bills)


@app.route("/bills/<int:bill_id>")
def one_bill(bill_id):
    for b in bills:
        if b["id"] == bill_id:
            return jsonify(b)
    abort(404, description="No such bill")


@app.post("/bills")
def add_bill():
    data = request.get_json()
    if not data or "customer" not in data:
        return jsonify({"error": "customer is needed"}), 400
    total = float(data["total"])
    if total <= 0:
        return jsonify({"error": "total has to be more than 0"}), 400
    bill = {"id": len(bills) + 1, "customer": data["customer"], "total": total, "paid": False}
    bills.append(bill)
    return jsonify(bill), 201


@app.get("/total")
def total():
    limit = request.args.get("limit", 0, type=int)
    return jsonify({"total": total_of([b for b in bills if b["total"] >= limit])})


if __name__ == "__main__":
    app.run(port=4952)
