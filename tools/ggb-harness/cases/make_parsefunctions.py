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
# The CAS returns NaN for these symbolic calls. Its cached XML value is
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
for entry in cases.cases:
    if entry["id"].startswith("parsefunctions-casreuse-"):
        entry["track_live_labels"] = True
cases.write()
