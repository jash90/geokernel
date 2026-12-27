"""`ParseToFunction(text, list)`: a function of the variables the texts of
the list name, or of `x` and `y` for an empty list, that follows its text
and the objects the text names.
"""

from caselib import Cases, setn

cases = Cases("parsefunctions")

cases.case("variables", [
    "n = 2",
    "t = \"u v + \" + n",
    "g = ParseToFunction(t, {\"u\", \"v\"})",
    "f = ParseToFunction(\"x n + y\", {})",
    "h = ParseToFunction(\"x+\", {})",
    "b = g(3, n)",
], [setn("n", 5), setn("n", -1)])

# ParserFunctionsFactory has two spellings. MyDouble takes the
# fractional part toward zero, even for an angle in radians.
history = [{"action": "undo"}, {"action": "redo"}, {"action": "reload_ggb"}]
for name in ["fractionalPart", "fractionalpart"]:
    for arg in ["-0.6", "-3.625", "2", "0", "370°", "-270°", "π", "1/3", "2^52",
                "{-1.6, -1, 0, 0.6, 2.8}", "{{-2.5, 0.3}, {4.1, 0}}"]:
        cases.case("fractionalpart", [f"a = {name}({arg})"], [{"action": "reload_ggb"}])
    cases.case("fractionalpart", ["n = -3.2", f"a = {name}(n)", "t = Text(a)",
                                  "d = FormulaText(a, false)"],
               [setn("n", value) for value in [-2, 0, 0.125, 3.99]] + history)
    for arg in ["x", "2 x + n", "n x^2", "sin(x)", "x/2"]:
        cases.case("fractionalpart", ["n = 2", f"f(x) = {name}({arg})",
                                      "a = f(-1.3)", "b = f(3)", "g = Derivative(f)",
                                      "c = g(2)", "d = f'(-0.2)", "t = Text(f)",
                                      "s = FormulaText(f)"],
                   [setn("n", -0.5), setn("n", 0)] + history)
    for bounds in ["0, 2", "-2, 0", "-1, 1", "0.1, 0.8"]:
        cases.case("fractionalpart", [f"f(x) = {name}(x)", f"v = Integral(f, {bounds})"],
                   [{"action": "reload_ggb"}])
for name in ["fractionalpart", "fractionalPart"]:
    for arg in ["x", "2x", "n x^2", "sin(x)", "3 + x/2"]:
        cases.case("fractionalreaders", ["n = -1", f"f(x) = {name}({arg})", "g = NDerivative(f)",
                                        "q = NDerivative(f, 2)", "u = g(1)", "v = f'(2)",
                                        "w = q(0)", "t = Tangent(0.5, f)"],
                   [setn("n", 2)] + history)
    for arg in ["{n, n/2, -n}", "{{n, 2.5}, {-1.5}}", "{{{n}}, {{n+0.6}}}", "{}"]:
        cases.case("fractionalreaders", ["n = -1.6", "l = " + arg, f"a = {name}(l)"],
                   [setn("n", 3.5)] + history)
    cases.case("fractionalreaders", [f't = "{name}(n x)"', "n = 2",
                                    "f = ParseToFunction(t)", "a = f(-1.25)"], [setn("n", 3)] + history)
# Without Giac the CAS returns NaN for these symbolic calls. Its cached XML value is
# a function with no defined samples when the construction is restored.
reload = {"action": "reload_ggb"}
for arg in ["x", "n x", "n x^2", "x + n"]:
    prefix = ["n = 2", f"f(x) = fractionalPart({arg})"]
    for call in ["Derivative(f)", "Derivative(f, 2)", "Integral(f)", "NDerivative(f)"]:
        cases.case("fractionalcas", prefix + ["g = " + call, "u = g(2)", "v = f'(2)"],
                   [reload, reload, setn("n", -1), setn("n", 0)] + history)
    for call in ["Integral(f, 0, 1)", "NIntegral(f, 0, 1)", "Integral(f, 1, 1)"]:
        cases.case("fractionalcas", prefix + ["g = " + call],
                   [reload, reload, setn("n", -1), setn("n", 0)] + history)
# Exercise hits before and after the cached symbolic result is restored.
def run(line):
    return {"action": "run", "line": line}


for call in ["Derivative(f)", "Integral(f)", "Integral(f, 0, 1)"]:
    source = ["n = 2", "f(x) = fractionalPart(n x)", "g = " + call]
    cases.case("casreuse", source + ["h = " + call, "b = IsDefined(g)"],
               [setn("n", -1), setn("n", 0), setn("n", 2)] + history)
    cases.case("casreuse", source, [{"action": "delete", "label": "g"}, reload,
                                    run("g = " + call), reload])
    cases.case("casreuse", source, [run('Rename(n, "m")'), reload, reload])
    cases.case("casreuse", source, [reload, run("f(x) = x^2"), reload,
                                    run("f(x) = fractionalPart(n x)"), reload])
    cases.case("casreuse", source, [reload, run("h = " + call), reload,
                                    setn("n", 0), setn("n", 2)])
# Deleting one of multiple readers, renaming a coefficient after
# reload, or changing the derivative order can expose an earlier cache.
base = ["n = 2", "f(x) = fractionalPart(n x)"]
for call in ["Derivative(f)", "Integral(f)", "Integral(f, 0, 1)"]:
    source = base + ["g = " + call, "h = " + call, "b = IsDefined(h)"]
    cases.case("caslifetime", source, [reload, run("Delete(g)"), setn("n", -1),
                                       run("k = " + call), reload, setn("n", 2)])
    for first in [[], [reload]]:
        cases.case("caslifetime", base + ["g = " + call], first + [
            run('Rename(n, "m")'), setn("m", 3), reload, setn("m", 1), reload])
    cases.case("caslifetime", base + ["g = " + call], [reload, run("Delete(g)"),
               run("g = " + call), setn("n", 4), reload])
for first in [[], [reload]]:
    cases.case("caslifetime", base + ["a = 1", "g = Integral(f, 0, a)"], first + [
        run("Delete(a)"), reload, run("h = Integral(f, 0, 1)"), setn("n", -1), reload])
    cases.case("caslifetime", base + ["m = 1", "g = Derivative(f, m)"], first + [
        setn("m", 2), reload, setn("m", 1), setn("m", 0), setn("m", 3), reload,
        setn("m", 2), setn("m", 1)])
for body in ["x + fractionalPart(1.5)", "fractionalPart(n) x",
             "fractionalPart(1.1234567893 x)", "fractionalPart(n x) + x^2"]:
    cases.case("caslifetime", ["n = 2", "f(x) = " + body, "g = Derivative(f)",
                              "h = Integral(f, 0, 1)"], [reload, setn("n", 2.5), reload])
# The XML position of the creator controls which constant later readers
# receive. A session can still reuse the first result before it is saved.
for before in [[], [reload]]:
    for creator in ["g", "h"]:
        for checkpoint in [[reload], [{"action": "undo"}, {"action": "redo"}]]:
            cases.case("casconstants", base + ["g = Integral(f)", "h = Integral(f)"],
                       before + [run("SetValue(c_1, 7)"), run(f"Delete({creator})")]
                       + checkpoint + [run("k = Integral(f)"), setn("n", 3), reload])
    cases.case("casconstants", base + ["g = Integral(f)"],
               before + [run("SetValue(c_1, -3)"), run("Delete(g)"), run("h = Integral(f)"),
                         setn("n", 1), reload, run("SetValue(c_1, 7)"), reload])
    cases.case("casconstants", base + ["g = Integral(f)", "h = Integral(f)"],
               before + [run("SetValue(c_1, 4)"), setn("n", 3), reload,
                         run("k = Integral(f)"), reload])
# The source shares its symbolic body across different CAS commands.
# A rename invalidates it on XML replay. Both old and new keys can remain.
rename = run('Rename(n, "m")')
restore = run('Rename(m, "n")')
for before in [[], [reload]]:
    for first, second in [("Integral(f)", "Derivative(f)"),
                          ("Derivative(f)", "Integral(f, 0, 1)"),
                          ("Integral(f, 0, 1)", "Derivative(f, 2)")]:
        source = base + ["g = " + first]
        cases.case("casrename", source, before + [rename, run("h = " + second),
                   reload, reload, restore, reload, setn("n", -1)])
        cases.case("casrename", source, before + [rename, reload, restore, reload, reload])
        cases.case("casrename", source, before + [rename, run("n = 5"),
                   reload, reload, setn("m", 3)])
        cases.case("casrename", source, before + [rename, setn("m", 4),
                   {"action": "undo"}, {"action": "redo"}, reload])
    cases.case("casrename", base + ["a = 1", "g = Derivative(f, a)"],
               before + [rename, setn("a", 2), reload, setn("a", 1),
                         restore, reload, setn("a", 2)])
    cases.case("casrename", ["n = 2", "b = 1", "f(x) = fractionalPart(n x) + b",
                             "g = Integral(f, 0, 1)"],
               before + [rename, run('Rename(b, "d")'), reload, reload,
                         restore, run('Rename(d, "b")'), reload])

# A live Giac request uses the old symbol, whereas a hit keeps the
# original coefficient object. Check a downstream number too.
for first, second in [("Integral(f)", "Derivative(f)"), ("Derivative(f)", "Derivative(f)"),
                      ("Derivative(f)", "Integral(f)"), ("Integral(f)", "Derivative(f, 2)")]:
    for before in [[], [reload]]:
        for edits in [[run("n = 5"), run("h = " + second)], [run("h = " + second), run("n = 5")]]:
            cases.case("casbindings", base + ["g = " + first],
                       before + [rename] + edits + [run("a = h(2)"), setn("n", 3),
                       setn("m", 7), reload, setn("m", 2)])
        cases.case("casbindings", base + ["g = " + first],
                   before + [rename, run("h = " + second), restore, setn("n", 3), reload])

for entry in cases.cases:
    if entry["id"].startswith(("parsefunctions-casreuse-", "parsefunctions-caslifetime-", "parsefunctions-casconstants-", "parsefunctions-casrename-", "parsefunctions-casbindings-")):
        entry["track_live_labels"] = True
cases.write()
