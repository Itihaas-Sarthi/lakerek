#!/usr/bin/env python3
"""Marks of a class: averages, grades and a table."""
from dataclasses import dataclass, field
from typing import Dict, List, Optional
import random


@dataclass
class Student:
    name: str
    year: int
    marks: List[int] = field(default_factory=list)

    def average(self) -> float:
        if not self.marks:
            return 0.0
        return sum(self.marks) / len(self.marks)

    @property
    def grade(self) -> str:
        score = self.average()
        if score >= 80:
            return "A"
        elif score >= 65:
            return "B"
        elif 50 <= score < 65:
            return "C"
        return "F"


class School:
    LIMIT = 3

    def __init__(self, name: str):
        self.name = name
        self.students: Dict[str, Student] = {}

    def enrol(self, student: Student) -> bool:
        if student.name in self.students or len(self.students) >= School.LIMIT:
            return False
        self.students[student.name] = student
        return True

    def find(self, name: str) -> Optional[Student]:
        return self.students.get(name)

    def ranking(self) -> List[Student]:
        return sorted(self.students.values(), key=lambda s: s.average(), reverse=True)

    @staticmethod
    def describe(count: int) -> str:
        return "1 student" if count == 1 else f"{count} students"


def bar(value: float, width: int = 20) -> str:
    full = int(value / 100 * width)
    return "#" * full + "." * (width - full)


def main():
    school = School("Hill School")
    data = [("Asha", 7, [91, 84, 78]), ("Ben", 8, [55, 61, 49, 70]), ("Chen", 7, [100, 95]), ("Dora", 9, [])]
    for name, year, marks in data:
        ok = school.enrol(Student(name, year, marks))
        print(f"{name}: {'enrolled' if ok else 'no room'}")
    print(School.describe(len(school.students)), "in", school.name)
    for place, student in enumerate(school.ranking(), start=1):
        average = student.average()
        print(f"{place}. {student.name:<6}|{bar(average)}| {average:5.1f} {student.grade}")
    found = school.find("Ben")
    if found is not None:
        found.marks.append(90)
        print("Ben now:", round(found.average(), 2), found.grade)
    if school.find("Zed") is None:
        print("Nobody called Zed")
    by_year: Dict[int, List[str]] = {}
    for student in school.students.values():
        by_year.setdefault(student.year, []).append(student.name)
    for year in sorted(by_year):
        print(year, by_year[year])
    best = max(school.students.values(), key=lambda s: max(s.marks))
    print("Highest single mark:", best.name, max(best.marks))
    print(all(s.average() > 50 for s in school.students.values()), any(len(s.marks) > 5 for s in school.students.values()))
    dice = [random.randint(1, 6) for _ in range(100)]
    print(len(dice), min(dice) >= 1, max(dice) <= 6)


if __name__ == "__main__":
    main()
