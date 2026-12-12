"""Record independent locus traces on the members of an open list path."""

from caselib import Cases, mv


cases = Cases("locuslist")
cases.case("open", [
    "A = (0, 0)",
    "B = (2, 0)",
    "C = (2, 2)",
    "D = (4, 2)",
    "a = Segment(A, B)",
    "b = Segment(C, D)",
    "s = {a, b}",
    "P = Point(s)",
    "Q = P + (1, 1)",
    "L = Locus(Q, P)",
], [mv("D", 3, 3)])

sides = [
    "A = (0, 0)",
    "B = (2, 0)",
    "C = (2, 2)",
    "D = (0, 2)",
    "a = Segment(A, B)",
    "b = Segment(C, B)",
    "c = Segment(C, D)",
    "d = Segment(D, A)",
    "r = Segment((4, 3), (6, 3))",
]
for topic, members in [("named", "{t, r}"), ("inline", "{{a, d, b, c}, r}")]:
    named = ["t = {a, d, b, c}"] if topic == "named" else []
    reader = ["R = Point(t, 0.375)"] if topic == "named" else []
    cases.case(topic, sides + named + [
        f"s = {members}",
        "P = Point(s)",
        "Q = P + (1, 1)",
        "L = Locus(Q, P)",
    ] + reader, [mv("C", 3, 2)])
cases.write()
