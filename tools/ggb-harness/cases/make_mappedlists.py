"""Named functions applied to lists and to their individual rows."""

from caselib import Cases, setn

cases = Cases("mappedlists")

# Read the mapped list, an item, and a numeric function of the whole
# result before and after the bindings are reconstructed.
steps = [setn("n", 1), {"action": "undo"}, {"action": "redo"},
         {"action": "reload_ggb"}, setn("n", 3), {"action": "reload_ggb"}]

bodies = ["x^2 + n", "n - 2 x", "sin(x) + n", "If(x < 3, n, x)", "x", "n"]
for body in bodies:
    base = ["n = 2", "L = {2, n, 8}", f"f(x) = {body}"]
    for expression in ["f(L)", "f({n, 3, 5})", "f(Reverse(L))", "f(Sequence(k, k, 1, n))"]:
        cases.case("values", base + [f"M = {expression}", "a = Length(M)",
                                     "b = Sum(M)", "u = Element(M, 1)"], steps)
    for expression in ["Sum(f(L))", "Sum(f(L + n))", "Sum(f(f(L)))",
                       "Sum(Zip(f(k), k, L))", "Sum(f(L)) / Length(L)"]:
        cases.case("readers", base + [f"a = {expression}"], steps)
    for source in ["{(2, n), (3, 4), (5, 6)}", "{true, n > 1, false}"]:
        cases.case("inputs", base + [f"S = {source}", "M = f(S)", "a = Sum(M)",
                                     "u = Element(M, 2)"], steps)
    for expression in ["f(M)", "Zip(f(row), row, M)"]:
        cases.case("matrices", base + ["M = {{1, n}, {3, 5}}", f"R = {expression}",
                                       "a = Length(R)", "b = Sum(Flatten(R))",
                                       "u = Element(R, 2, 1)"], steps)

for command in ["Sum", "Product", "Mean"]:
    for booleans in ["{true, n > 1, true}", "{n < 2, true, n > 2}", "{true, false}"]:
        cases.case("weighted", ["n = 2", "L = {2, n, 8}", f"B = {booleans}",
                                f"a = {command}(L, B)"], steps)

cases.write()
