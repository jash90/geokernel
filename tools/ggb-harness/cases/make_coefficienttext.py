"""Commands returning numbers as coefficients in value and definition text."""

from caselib import Cases, mv, setn

cases = Cases("coefficienttext")
reload = {"action": "reload_ggb"}
history = [{"action": "undo"}, {"action": "redo"}, reload]
change = {"action": "redefine", "line": "l = {3, 5}"}
plane = ["A = (1, 2)", "B = (4, 1)", "C = (2, 5)", "n = 3", "l = {2, 1, 4}",
         "g(x) = x^3 - x", "q1 = Polygon(A, B, C)"]
edits = [mv("A", 3, -1), setn("n", 5), change, reload, mv("B", 0, 3)]

# Anonymous, named, and literal coefficients in the plain algebra text.
for line in ["f = Element(l, 1) x^2", "f: y = Length(l) x^3", "f = l(1) x^2 + x",
             "f(t) = Length(l) t", "f(t) = Derivative(g) + 1", "f(t) = l(1) t^2",
             "f(x) = Element(l, 1) x^2", "f(x) = l(2) x", "f(x) = Max(l) x",
             "f(x) = Element(l, 1) x^2 + Element(l, 2) x", "f(x) = Slope(Line(A, B)) x + 1",
             "f(x) = Length({x, 1}) x", "f(x) = x UpperSum(g, 0, 1, n)",
             "f(x) = If(Area(q1) > 2, x, -x)", "f(x) = Max(l) - Min(l) x",
             "f(x) = n x^2", "f(x) = 2 x^2", "f(t) = n t", "f(t) = 3 t"]:
    cases.case("value", plane + [line, "u = f(2)", 's = "" + f'], edits)
for line in ["f(x, y) = Length(l) x + y", "f(x, y) = Element(l, 1) x y + Area(q1)",
             "f(a, b) = Length(l) a + b", "f(a, b) = n a + b"]:
    cases.case("value", plane + [line, "u = f(2, 3)", 's = "" + f'], edits)

for body in ["x^Length(l) + y = 1", "y^2 = Length(l) x^3",
             "Length({1, 2}) x^3 + y^3 = 1", "Sum({1, -1}) x^3 + y = 1",
             "Length(l) x^3 + y^3 = 1", "n x^3 + y^3 = 1", "Element(l, 1) x^3 + y^3 = 1",
             "Max(l) x^3 + y^3 = 1", "x^3 + y^3 = Sum(l)"]:
    lines = ["n = 3", "l = {2, 1, 4}", "d: " + body]
    cases.case("equation", lines, [change, setn("n", 1)] + history)
    cases.case("equationtext", lines + ["v = Text(d)", "p = FormulaText(d)",
                                      "r = FormulaText(d, false)", "q = Text(d, false)"],
               [change, setn("n", 1)] + history)

for coefficient in ["Length(l)", "Element(l, 1)", "Max(l)", "n", "a", "2", "Sum(l)"]:
    for term in ["x", "x^2", "(x + 1)", "sin(x)", "2 x"]:
        cases.case("texts", ["n = 3", "l = {2, 1, 4}", "a = Length(l)",
                             f"f(x) = {coefficient} {term}", "v = Text(f)",
                             "d = Text(f, false)", "p = FormulaText(f)",
                             "r = FormulaText(f, false)"],
                   [change, setn("n", 2)] + history)
# The variable of a function-valued operand survives arithmetic unless
# the expression uses its own formal parameter.
for body in ["g + 1", "g + t", "Derivative(g) + 1", "Derivative(g) + t",
             "h + 1", "h + t", "Derivative(h) + 1", "Derivative(h) + t",
             "NDerivative(g) + 1", "Integral(g) + 1", "2g", "3 + g",
             "g(2) + 1", "g(t) + 1", "If(n > 1, g, g) + 1"]:
    cases.case("parameters", ["n = 2", "g(x) = n x^3 - x", "h(u) = n u^2 + 1",
                              f"f(t) = {body}", "a = f(2)", 's = "" + f'],
               [setn("n", 4), setn("n", 1)] + history)

# A dependent equation may lose its defined value while preserving
# its type and definition across an exponent change.
for power in ["n", "Length(l)"]:
    for exponent in [1, 2, 3, 4]:
        update = setn("n", exponent) if power == "n" else {
            "action": "redefine", "line": "l = {" + ", ".join(["2"] * exponent) + "}"}
        for readers in [[], ["v = Text(d)", "r = FormulaText(d, false)"]]:
            cases.case("powers", ["n = 3", "m = 0", "l = {1, 2, 3}",
                                  f"d: x^{power} + y = 1"] + readers,
                       [update, setn("m", 1)] + history + [setn("n", 4),
                       {"action": "redefine", "line": "l = {1, 2, 3, 4}"}, reload])
# The expression type in an opened file also affects later edits.
for first in [1, 2, 3, 4]:
    for rhs in ["x^n + y = 1", "x^n + y^2 = 1", "x^n + Length(l) y = 2"]:
        start = [f"n = {first}", "l = {1, 2, 3}", "d: " + rhs]
        for extra in [[], ["v = Text(d)", "p = FormulaText(d, false)"]]:
            cases.case("reopened", start + extra, [reload, setn("n", 4), setn("n", 2),
                       setn("n", 1), setn("n", 0), setn("n", 3)] + history)
    for extra in [[], ["v = Text(d)", "p = FormulaText(d, false)"]]:
        cases.case("reopened", [f"n = {first}", "d: x^n + y = 1"] + extra, [
                   reload, setn("n", 0.5), setn("n", 3), reload, setn("n", 1)])
        # The reference can replace a line or conic with an implicit
        # curve and put a new object under the same label.
        cases.cases[-1]["track_live_labels"] = True
# Variable names are tokens, even after a number, before a superscript
# or next to a different dummy variable in a nested command.
for expr in ["f(t) = g + 2t", "f(t) = g + t²", "f(t) = g + 2t^2",
             "f(x) = h + 2x", "f(a_{1}) = g + a_{1}",
             "f(t) = g + Sum(Sequence(t, t, 1, 3))",
             "f(t) = g + Sum(Sequence(s, s, 1, 3))",
             "f(t) = g + 2(t - 1)", "f(t) = g + 2π t", "f(t) = Derivative(h) + 2t"]:
    cases.case("tokens", ["n = 2", "g(x) = n x^3 - x", "h(u) = n u^2 + 1"],
               [{"action": "run", "line": line} for line in [expr, "a = f(2)", 's = "" + f']]
               + [setn("n", 4), setn("n", 1)] + history)
    cases.cases[-1]["track_live_labels"] = True
for expr in ["If(n > 1, 2, 3) x", "2 If(n > 1, x + 1, x)", "Element(m, 1, 2) x",
             "Max(n, 2) x", "Sum(k, k, 1, 3) x", "Sum(l, 2) x", "Min(l) x + 3x",
             "Max(l) (x + 1)", "If(n > 1, n, Length(l)) x"]:
    cases.case("tokens", ["n = 2", "l = {2, 3, 5}", "m = {{1, 2}, {3, 4}}"],
               [{"action": "run", "line": line} for line in ["f(x) = " + expr,
                 "v = Text(f)", "w = Text(f, false)", "p = FormulaText(f)", "q = FormulaText(f, false)"]]
               + [setn("n", 1), setn("n", 4)] + history)
    cases.cases[-1]["track_live_labels"] = True
for value in ["g + 1", "Derivative(g) + 1", "g + t"]:
    cases.case("tokens", ["g(x) = x^3", "f(t) = " + value, 's = "" + f'],
               [{"action": "redefine", "line": "g(u) = u^2"}] + history)
for first in [1, 2, 3]:
    for reader in ['s = "" + d', "p = FormulaText(d, false)"]:
        cases.case("tokens", [f"n = {first}", "d: x^n + y = 1", reader],
                   [reload, setn("n", 2), {"action": "run", "line": 'Rename(d, "j")'},
                    reload, setn("n", 4)] + history)
        cases.cases[-1]["track_live_labels"] = True
    cases.case("tokens", [f"n = {first}", "d: x^n + y = 1"],
               [reload, setn("n", 2), {"action": "run", "line": "d: x^n + y^2 = 1"},
                setn("n", 3)] + history)
# GeoFunction.applyNumberSymb distinguishes the parameter itself from
# an expression in the parameter. Explicit applications keep their argument.
for expr in [
    "f(x) = g + 2x", "f(u) = h + 2u", "f(t) = g + (t + t)", "f(t) = (g + t) t",
    "f(t) = g * 2 + t", "f(t) = g + t - t", "f(t) = 2(g + t)", "f(t) = g * (t + 1)",
    "f(t) = g(t) + 2t", "f(t) = h(t) + t^2", "f(t) = g(t) + h + 2t",
    "f(t) = g + h(t)", "f(t) = g + h(t) + t", "f(t) = g + h(t) + 2t",
    "f(t) = g + (2 + 3)", "f(t) = g + Sum(Sequence(t^2, t, 1, 3))",
    "f(t) = g + Sum(t, t, 1, 3)", "f(t) = g + Sum(k t, k, 1, 3)",
    "f(t) = g + sin(t)", "f(t) = 2t + g", "f(t) = t^2 + g",
    "f(t) = g + t t", "f(t) = g t", "f(t) = g + 1t", "f(t) = t + g",
    "f(t) = Derivative(g) + t", "f(t) = Derivative(g) + t^2", "f(t) = g",
    "f(t) = g + t / 2", "f(t) = sin(g) + 2t", "f(t) = sin(g(t)) + 2t",
]:
    cases.case("formals", ["n = 2", "g(x) = n x^3 - x", "h(u) = n u^2 + 1"],
               [{"action": "run", "line": line} for line in [expr, "a = f(2)", 's = "" + f']]
               + [setn("n", 4), setn("n", 1)] + history)
    cases.cases[-1]["track_live_labels"] = True
for expr in ["Min(n, 2)", "Max(3, n)", "Sum(j^2, j, 1, n)", "Product(j + 1, j, 1, n)",
             "Sum(Sum(i + j, i, 1, 3), j, 1, n)", "Element({{n, 3}, {4, n}}, 2, 2)"]:
    cases.case("formals", ["n = 2", "f(x) = " + expr + " x", "v = Text(f)",
                           "w = Text(f, false)", "p = FormulaText(f)", "q = FormulaText(f, false)"],
               [setn("n", 1), setn("n", 4)] + history)
# A nested function command is evaluated at its own parameter on file
# read. While editing, a change of branch keeps the original parameter.
for value in [
    "If(n > 1, g, g) + 1", "If(n > 1, h, g) + 1", "If(n > 1, g, h) + 1",
    "If(n > 1, g, h) + t", "If(n > 1, g(t), h(t)) + 1", "2 If(n > 1, g, h)",
    "Derivative(g) + t", "Derivative(g) + 1", "Derivative(h) + 2",
    "Derivative(g) - 2", "g + 1", "g(t) + 1",
]:
    for first in [1, 2]:
        cases.case("commandvariables",
                   [f"n = {first}", "g(x) = x^3", "h(v) = v^4",
                    "f(t) = " + value, 's = "" + f', "a = f(2)"],
                   [setn("n", 3 - first), {"action": "redefine", "line": "g(u) = u^2"}]
                   + history + [setn("n", first), reload])
        cases.cases[-1]["track_live_labels"] = True
# Parentheses and scalar functions keep explicit applications. A command
# can still choose its own parameter on the next read, even in a sum.
for command in [
    "f(t) = sin(g) + 1", "f(t) = (g) + 1", "f(t) = 2(g) + 1", "f(t) = cos(g) + 1",
    "f(x) = sin(g) + x^2", "f(x) = Derivative(g) + x^2",
    "f(t) = If(n > 5, g) + 1", "f(t) = If(n > 5, If(n > 2,g,h), h) + 1",
    "f(t) = If(n > 5, h, If(n > 2,g,h)) + 1", "f = g + 1",
    "f(t) = w + Sum(k t,k,1,3)", "f(t) = g + Derivative(g)",
    "f(t) = sin(g) + Derivative(g)", "f(t) = g + If(n > 5, g, g)",
    "f(t) = (g - 1) + 1",
]:
    cases.case("wrapped",
               ["g(x) = x^3", "h(v) = v^4", "w(k) = k^3", "n = 3", command,
                's = "" + f', "a = f(3)"],
               [setn("n", 6), {"action": "redefine", "line": "g(u) = u^2"}]
               + history + [setn("n", 2), reload])
    cases.cases[-1]["track_live_labels"] = True
# The selected function has a different parameter at n=3.
cases.case("wrapped", ["g(x) = x^3", "h(v) = v^4", "n = 3"],
           [{"action": "run", "line": "f(x) = g(x) + If(n > 5, g, h)"},
            setn("n", 6), {"action": "run", "line": "f(x) = g(x) + If(n > 5, g, h)"},
            {"action": "run", "line": 's = "" + f'}] + history)
cases.cases[-1]["track_live_labels"] = True
# The variable of a sequence of functions can be distinct from both
# the first function and the local index, including on the next read.
for command in [
    "f(t) = w + Sum(k t,k,1,3)", "f(t) = w + Sum(j t,j,1,3)",
    "f(t) = h + Sum(k t,k,1,3)", "f(x) = h + Sum(k x,k,1,3)",
    "f(t) = g + Sum(k t,k,1,3)", "f(t) = w + Sum(j t,j,1,3) + t",
    "f(k) = w(k) + Sum(k t,k,1,3)", "f(t) = h + Sum(Sequence(k t,k,1,3))",
    "f(t) = h + Sum(k t^2,k,1,3)", "f(t) = h + Sum(t,k,1,3)",
    "f(v) = h(v) + Sum(k v,k,1,3)", "f(v) = h(v) + Sum(k t,k,1,3)",
    "f(x) = h(v) + Sum(k t,k,1,3)", "f(t) = Sum(k t,k,1,3)",
    "f(t) = Sum(k t,k,1,3) + h", "f(t) = h + Sum(v t,v,1,3)",
]:
    cases.case("foldnames", ["g(x) = x^3", "h(v) = v^4", "w(k) = k^3", "n = 3"],
               [{"action": "run", "line": line} for line in
                [command, 's = "" + f', "a = f(3)"]] +
               [reload, reload, setn("n", 4), *history])
    cases.cases[-1]["track_live_labels"] = True

# A read straight after changing the parameter can detach the old
# variable before any other edit has stored a new undo point.
for command in [
    "f(x) = Derivative(g) + x^2", "f(t) = g + Derivative(g)",
    "f(t) = sin(g) + Derivative(g)", "f(t) = g + If(n > 5, g, g)",
    "f(t) = g + 1", "f(x) = Derivative(g) + g(x)",
]:
    cases.case("readcommand", ["g(x) = x^3", "n = 3", command,
                               's = "" + f', "a = f(3)"],
               [{"action": "redefine", "line": "g(u) = u^2"}, reload, reload,
                {"action": "redefine", "line": "g(x) = x^4"}] + history)
    cases.cases[-1]["track_live_labels"] = True
# The variable of a sum of functions can be chosen independently
# of the index and the surrounding parameter. Capture both reads.
def sum_read(source, command, topic="sumletters"):
    cases.case(topic, source + ["n = 3"],
               [{"action": "run", "line": line} for line in
                [command, 's1 = "" + f', "a1 = f(3)"]] +
               [reload, reload, setn("n", 4), *history])
    cases.cases[-1]["track_live_labels"] = True


for letter in ["a", "k", "q", "s", "u", "v", "w"]:
    sum_read([f"p({letter}) = {letter}^3"],
             f"f({letter}) = p({letter}) + Sum({letter} t,{letter},1,3)")
for command in [
    "f(x) = g(x) + Sum(k t,k,1,3)", "f(x) = Sum(k t,k,1,3)",
    "f(t) = Sum(k t,k,1,3) + t", "f(t) = Sum(t,t,1,3)",
    "f(t) = t^2 + Sum(k t,k,1,3)", "f(t) = Sum(Sequence(k t,k,1,3))",
    "f(t) = Sum(k t,k,1,3) + g(t)", "f(t) = h + Sum(t,t,1,3)",
    "f(t) = h + Sum(Sequence(t,t,1,3))", "f(t) = g + Sum(k t,k,1,3) + t",
    "f(x) = h + Sum(k x,k,1,3) + x", "f(t) = Sum(k x,k,1,3)",
    "f(t) = 2t + Sum(k t,k,1,3)", "f(x) = g(x) + Sum(k x,k,1,3)",
]:
    sum_read(["g(x) = x^3", "h(v) = v^4"], command)

# Distinguish an enclosing function parameter from a local index.
for command in [
    "f(k) = k^2 + Sum(k^2,k,1,3)", "f(k) = Sum(k^2,k,1,3)",
    "f(k) = k + Length(Sequence(k,k,1,3))",
    "f(k) = k + Product(k,k,1,3)", "f(k) = Product(k,k,1,3)",
    "f(t) = Sum(k t,k,1,3) + t + 1", "f(t) = t + Sum(k t,k,1,3) + 1",
    "f(t) = t + (Sum(k t,k,1,3) + 1)", "f(t) = t^2 + Sum(k t,k,1,3) + t",
    "f(u) = Sum(k u + x + t,k,1,3)", "f(u) = Sum(k u + t + x,k,1,3)",
    "f(u) = Sum(k x + t,k,1,3)", "f(u) = Sum(k t + x,k,1,3)",
    "f = Sum(g(k) t,k,1,3)", "f(t) = Sum(g(k) t,k,1,3)",
    "f(x) = h + Sum(k x,k,1,3) + 1", "f(x) = h + Sum(k x,k,1,3) + 2x",
    "f(x) = h + Sum(k x,k,1,3) + x^2", "f(x) = h + Sum(k x,k,1,3) + x + 1",
    "f(x) = g + Derivative((g))", "f(x) = g + Element({g, h},1)",
    "f(t) = Sum(Sequence(t,t,1,3))", "f(t) = Sum(t^2,t,1,3)",
    "f(x) = Sum(x,x,1,3)", "f(x) = Sum(x^2,x,1,3)",
    "f(x) = Sum(k,k,1,3)", "f(t) = Sum(k,k,1,3)",
    "f(t) = Sum(k^2,k,1,3)", "f(t) = Sum(Sequence(k^2,k,1,3))",
    "f(v) = h(v) + Sum(t,t,1,3)", "f(v) = h(v) + Sum(Sequence(t,t,1,3))",
    "f(t) = Sum(Sequence(k t,k,1,3)) + t", "f(t) = Sum(k t,k,1,3)",
]:
    sum_read(["g(x) = x^3", "h(v) = v^4"], command, "sumscopes")

# More than one unbound variable creates a function of several
# arguments. Test both their order and the actual accepted arity.
for lhs in ["f(u)", "f(t)", "f(x)", "f"]:
    for body in ["k u + x + t", "k u + t + x", "k x + t", "k t + x",
                 "k t + n x", "k x + n t"]:
        cases.case("sumarguments", ["n = 3"],
                   [{"action": "run", "line": line} for line in
                    [f"{lhs} = Sum({body},k,1,3)", 's1 = "" + f',
                     "a1 = f(3)", "a2 = f(3,5)", "a3 = f(3,5,7)"]] +
                   [setn("n", 4), reload, reload, *history])
        cases.cases[-1]["track_live_labels"] = True

# The number of arguments is fixed by the resulting function.
# Exercise explicit declarations next to sums of functions.
for names in ["a,b,c", "t,u,x", "x,y,z,t", "a,b,c,d,e", "a,b,c,d,e,f,g,h,i,j,k,l,m,o,p,q,r"]:
    variables = names.split(",")
    formula = " + ".join(f"{i + 1} {x}" for i, x in enumerate(variables))
    args = [str(2 * i + 1) for i in range(len(variables))]
    for call in [", ".join(args), ", ".join(args[:-1]), ", ".join(args + ["1"]), "3, 5"]:
        cases.case("callarguments", ["n = 2"],
                   [dict(action="run", line=f"F({names}) = n + {formula}"),
                    dict(action="run", line=f"r = F({call})"),
                    setn("n", 4), reload, *history])
        cases.cases[-1]["track_live_labels"] = True

# Desktop's two-coordinate evaluator preserves the remaining arguments
# of the last full evaluation. The full values and the projections are
# both observable when there is more than one call.
for named in [False, True]:
    for formula in ["a + 2 b + 3 c", "a + 2 b + 3 c + n", "n c + a b"]:
        for calls in [["p = F(0,1,n)"], ["p = F(0,1,n)", "q = F(2,3,7)"],
                      ["p = F(2,3,7)", "q = F(0,1,n)"],
                      ["p = F(1,2,n) + F(2,1,7)"]]:
            definition = "F(a,b,c) = " + formula
            start = ["n = 2"] + ([definition] if named else [])
            lines = ( [] if named else [definition]) + calls
            cases.case("callorder", start,
                       [dict(action="run", line=line) for line in lines] +
                       [setn("n", 4), reload, setn("n", 3), *history])
            cases.cases[-1]["track_live_labels"] = True

# The same label can be a function operand, a command argument,
# and a member of a literal list within one expression.
for body in [
    "g + Derivative((g))", "g + Derivative(g)", "g + Element({g, h}, 1)",
    "g + Element({h, g}, 1)", "g + If(n > 2,g,h)", "g + If(n > 4,g,h)",
    "Derivative(g) + x^2", "Derivative((g)) + x^2",
    "Integral(g) + x^2", "g + Integral(g)",
    "g + (g)", "g(x) + (g)", "g + g(x)", "sin(g) + g",
]:
    cases.case("parameterreads", ["g(x) = x^3", "h(x) = x^4", "n = 3"],
             [dict(action="run", line=line) for line in
              ["f(x) = " + body, 's1 = "" + f', "a1 = f(3)"]] +
             [dict(action="redefine",line="g(u) = u^2"), reload, reload,
              setn("n", 1), *history])
    cases.cases[-1]["track_live_labels"] = True

# Commands as literal coefficients in all three classes of equations.
# Exercise the original spelling, numeric values and the saved equation.
for coefficient in ["Length(l)", "Element(l, 1)", "Max(l)", "Sum(l)"]:
    for body in ["x + {} y = 9", "x^2 + {} y^2 = 9", "x^3 + {} y^3 = 9"]:
        for readers in [[], ["v = Text(d)", "w = Text(d, false)",
                             "p = FormulaText(d)", "r = FormulaText(d, false)"]]:
            cases.case("coefficientedits",
                       ["l = {2, 1, 4}", "d: " + body.format(coefficient)] + readers,
                       [change, reload, dict(action="redefine", line="l = {1}"),
                        *history, dict(action="redefine", line="l = {0, 0}"), reload])
            cases.cases[-1]["track_live_labels"] = True

# What remains of an earlier call when a reader stops calling, is
# deleted, or invokes a second N-var function through the first?
for direct in [[], ["q = F(0,0,6)"]]:
    for rhs in ["If(n > 2, F(0,1,4), 0)", "If(n > 2, F(0,1,n), F(0,1,7))",
                "If(n > 2, F(0,1,n), G(0,1,n))", "G(0,0,6) + F(1,2,3)",
                "F(1,2,3) + G(0,0,6)", "F(1,2,n)", "G(1,2,n)"]:
        for f in ["a + 2 b + 3 c", "G(a,b,c)"]:
            lines = ["G(a,b,c) = a + b + c", "F(a,b,c) = " + f] + direct + ["p = " + rhs]
            cases.case("callchanges", ["n = 3"],
                       [dict(action="run", line=line) for line in lines] +
                       [setn("n", 1), *history, setn("n", 5),
                        dict(action="delete", label="p"), *history])
            cases.cases[-1]["track_live_labels"] = True

# Full calls in a one-variable function. Numeric readers, text and
# the plane slice of the source function are independently observable.
for definition, call in [
    ("G(a,b) = a + b", "G(x, 1)"),
    ("F(a,b,c) = a + b + c", "F(x, 1, 2)"),
    ("F(a,b,c) = a + b + c", "F(1, x, 2)"),
    ("F(a,b,c) = a + b + c", "F(1, 2, x)"),
    ("G(a,b) = a^2 + n b", "G(x, n) + x"),
    ("F(a,b,c) = a b + n c", "F(x, 1, n)"),
    ("F(a,b,c) = a b + n c", "F(x, 1, x^2)"),
    ("F(a,b,c) = a b + n c", "F(x, x, x) + F(2, 1, n)"),
    ("F(a,b,c,d) = a b + c d", "F(x, 1, x, 2)"),
]:
    for v in ["x", "t"]:
        for reads in [[], ["u = h(3)", 's = "" + h']]:
            lines = [definition, f"h({v}) = " + call.replace("x", v)] + reads
            cases.case("callbodies", ["n = 2"],
                       [dict(action="run", line=line) for line in lines] +
                       [setn("n", 4), reload, setn("n", 3), *history])
            cases.cases[-1]["track_live_labels"] = True

# An asymmetric map detects a swap of any two arguments, even in
# a call nested at the start or end of the outer argument run.
for name, formula, body in [
    ("F", "a + b + c", "F(x, n, 2)"),
    ("F", "a + b + c", "F(1, n, x)"),
    ("F", "a + b + c", "F(F(x, 1, 2), n, F(1, 2, x))"),
    ("D", "a + 10 b + 100 c", "D(1, 2, x)"),
    ("D", "a + 10 b + 100 c", "D(D(x, 1, 2), n, x)"),
    ("D", "a + 10 b + 100 c", "D(1, D(1, x, n), 4)"),
    ("D", "a + 10 b + 100 c", "D(x, n, D(x, 1, 2))"),
]:
    for v in ["x", "t"]:
        for initial in [[], ["w = " + name + "(0,0,9)"]]:
            lines = [f"{name}(a,b,c) = {formula}"] + initial + [
                f"h({v}) = " + body.replace("x", v), "u = h(3)", 's = "" + h']
            cases.case("nestedcalls", ["n = 2"],
                       [dict(action="run", line=line) for line in lines] +
                       [setn("n", 4), reload, setn("n", 3), *history])
            cases.cases[-1]["track_live_labels"] = True

# Body creation sets the initial full call. A numeric reader may replace
# it. Reopening updates the readers after the bodies have been created.
for expr in [
    "F(x, 1, n)", "F(x + 2, n, x + 3)", "F(x, 2, x + n)",
    "F(x, x, n) + F(2, n, x)", "F(x, n, 2) F(1, x, n)",
    "F(x, 1, n) + G(2, x, n)", "F(x, n, G(x, 1, 2))",
]:
    for direct in [[], ["w = F(0,0,9)"], ["w = F(0,1,n)"], ["w = G(1,2,7)"]]:
        lines = ["G(a,b,c) = a + b + c", "F(a,b,c) = a + 2 b + 3 c"] + direct
        lines += ["h(x) = " + expr, "u = h(3)", 's = "" + h']
        cases.case("bodyreads", ["n = 2"],
                   [dict(action="run", line=line) for line in lines] +
                   [setn("n", 4), *history, setn("n", 5),
                    dict(action="delete", label="h"), *history])
        cases.cases[-1]["track_live_labels"] = True

# Invoking a function with an expanded call must not supply new
# arguments to the source, including when both occur in one expression.
for reader in [
    "u = h(3)", "u = h(n)", "u = h(3) + F(1,2,7)", "u = F(1,2,7) + h(3)",
    "u = F(1,2,n) + h(3)", "u = F(h(3),h(2),n)", "u = h(F(1,2,7))",
    "k(x) = h(x) + F(x,1,7)", "k(x) = F(x,1,7) + h(x)",
]:
    for rhs in ["F(x,1,n)", "F(1,2,x)", "F(x,1,x+n)"]:
        lines = ["F(a,b,c) = a + b + c", "w = F(0,0,9)", "h(x) = " + rhs, reader]
        cases.case("expandedcalls", ["n = 2"],
                   [dict(action="run", line=line) for line in lines] +
                   [setn("n", 4), reload, setn("n", 3), *history])
        cases.cases[-1]["track_live_labels"] = True

# Calculus must see the expanded function, including repeated arguments
# and a local variable passed in a non-leading position.
for definition, call in [
    ("F(a,b,c) = a + 2 b + 3 c", "F(x, 1, 2)"),
    ("G(a,b) = a^2 + b", "G(x, 1)"),
    ("F(a,b,c) = a + 2 b + 3 c", "F(2, n, x)"),
    ("F(a,b,c) = a b + n c", "F(x, x, n)"),
    ("F(a,b,c) = a + n b + 3 c", "F(x^2, F(x, 1, 2), x + 1)"),
    ("G(a,b) = a^2 + b", "G(1 + x, x)"),
    ("F(a,b,c,d) = a b + c d", "F(2, 1, x, n)"),
    ("F(a,b,c) = a + b c", "F(3, x, n) + F(2, 1, x)"),
]:
    for reader in ["v = Derivative(h)", "v = h'(2)", "R = Root(h)",
                   "v = Integral(h)", "r = Tangent(1, h)", "k = Degree(h)",
                   "k = Length(h, 0, 1)", "k = Integral(h, 0, 1)",
                   "R = Root(h, -20, 20)", "v = NDerivative(h)"]:
        cases.case("callcalculus", ["n = 2", definition, "h(x) = " + call, reader],
                   [setn("n", 4), reload, setn("n", 3), *history])
        cases.cases[-1]["track_live_labels"] = True

# A non-default parameter can occur in two slots. A reader through
# another function must substitute the translated argument both times.
for variable in ["t", "x", "u"]:
    for reader in ["v = h'(2)", "v = k'(2)", "v = Derivative(h)", "v = Derivative(k)",
                   "r = Tangent(1, k)", "v = Degree(k)", "v = Integral(h)"]:
        cases.case("callparameters",
                   ["n = 2", "F(a,b,c) = a + n b c",
                    f"h({variable}) = F(1, {variable}, {variable})", "k(x) = h(x + 1)", reader],
                   [setn("n", 4), reload, setn("n", 3), *history,
                    dict(action="redefine", line="F(a,b,c) = a + n b + c"), *history])
        cases.cases[-1]["track_live_labels"] = True

# A second function reads a fold whose printed heading changes on save.
# Check both the values before the read and dependencies after it.
for op in ["Sum", "Product"]:
    for name in ["m", "k"]:
        for before in [True, False]:
            for call in ["f(x)", "f(x) + 1", "f(x) + x"]:
                start = ["g(x) = x^2"]
                f = [f"f({name}) = 2 {op}({{g, {name}}})"]
                parameter = [f"{name} = 3"]
                start += (parameter + f) if before else (f + parameter)
                cases.case("foldreaders",
                           [*start, "h(x) = " + call, "a = f(2)", "b = h(2)"],
                           [setn(name, 4), *history, setn(name, 5), *history])
                cases.cases[-1]["track_live_labels"] = True

# Full calls in both coordinates, including the anonymous Curve consumed
# by a derivative, and in both sides of a two-variable equation.
for definition, call in [
    ("F(a,b,c) = a + 2 b + 3 c", "F(t,1,2)"),
    ("F(a,b,c) = a + n b + 3 c", "F(2,t,n)"),
    ("F(a,b,c) = a b + c", "F(t,n,t)"),
    ("F(a,b,c) = a^2 + b c", "F(t,n,t)"),
    ("F(a,b,c,d) = a + b c + d", "F(t,t,n,1)"),
    ("G(a,b) = a^2 + b", "G(t,1)"),
]:
    for x, y in [(call, "t^2"), ("t", call)]:
        curve = f"Curve({x}, {y}, t, 0, 1)"
        for reader in ["v = Derivative(w)", "v = NDerivative(w)", "p = Length(w, 0, 1)",
                       f"v = Derivative({curve})"]:
            named = [] if "Curve" in reader else ["w = " + curve]
            cases.case("callcurves", ["n = 2", definition, *named, reader],
                       [setn("n", 4), reload, setn("n", 3), *history])
            cases.cases[-1]["track_live_labels"] = True

for definition, letter, last in [
    ("F(a,b,c) = a + 2 b + 3 c", "F", ",1"),
    ("F(a,b,c) = a^2 + b c", "F", ",n"),
    ("F(a,b,c) = n a + b + c", "F", ",1"),
    ("F(a,b,c,d) = a + n b + c d", "F", ",n,2"),
    ("G(a,b) = a^2 + b", "G", ""),
]:
    for args, other in [("x,y", "3"), ("y,x", "n"), ("x,1", "y"), ("x,x", "y")]:
        call = f"{letter}({args}{last})"
        for relation in [call + " = " + other, other + " = " + call]:
            cases.case("callequations", ["n = 2", definition, "e: " + relation],
                       [setn("n", 4), reload, setn("n", 3), *history])
            cases.cases[-1]["track_live_labels"] = True

# The curve record alone checks the interval. Probe the coordinates of
# the derivative, including endpoints, and the same calls after a re-read.
for definition, x, y in [
    ("F(a,b,c) = a + 2 b + 3 c", "F(t,1,2)", "t^2"),
    ("F(a,b,c) = a + n b + 3 c", "t", "F(2,t,n)"),
    ("F(a,b,c) = a b + c", "F(t,n,t)", "F(t,t,n)"),
    ("F(a,b,c) = a^2 + b c", "F(t,n,t)", "t^2"),
    ("F(a,b,c,d) = a + b c + d", "F(t,t,n,1)", "t"),
    ("G(a,b) = a^2 + b", "G(t,1)", "t^2"),
]:
    curve = f"Curve({x}, {y}, t, 0, 1)"
    for op in ["Derivative", "NDerivative"]:
        for named in [True, False]:
            source = ["w = " + curve, f"v = {op}(w)"] if named else [f"v = {op}({curve})"]
            cases.case("curvesamples", ["n = 2", definition, *source, "A = v(0)",
                       "B = v(0.5)", "C = v(1)"],
                       [setn("n", 4), reload, setn("n", 3), *history])
            cases.cases[-1]["track_live_labels"] = True

for definition in ["F(a,b,c) = a + 2 b + 3 c", "F(a,b,c) = a + n b + 3 c"]:
    for call in ["F(y,x,1)", "F(x,1,y)", "F(F(x,y,0),y,1)", "F(x,y,x+y)",
                 "F(x,y,n) + F(2,x,y)", "F(n,F(x,y,n),x)"]:
        cases.case("nestedlines", ["n = 2", definition, f"e: {call} = 3",
                   "A = Intersect(e, xAxis)", "B = Intersect(e, yAxis)"],
                   [setn("n", 4), reload, setn("n", 3), *history])
        cases.cases[-1]["track_live_labels"] = True

# The callee can have its own iterator in addition to the one at
# the call site. The three arguments need distinct coefficients.
for definition in ["F(a,b,c) = a + 2 b + 3 c", "F(a,b,c) = a + 5 c + Sum(b*j, j, 1, 2)"]:
    for call in ["F(y,n,x)", "F(x,n,y)", "Sum(F(x,k,y), k, 1, 3)",
                 "Sum(F(x,k,y), k, 1, n)", "F(x,Sum(n*j,j,1,3),y)"]:
        cases.case("calliterators", ["n = 2", definition, f"e: {call} = 10",
                   "A = Intersect(e, xAxis)", "B = Intersect(e, yAxis)"],
                   [setn("n", 4), reload, setn("n", 3), *history])
        cases.cases[-1]["track_live_labels"] = True
    for call in ["F(x,n,1)", "Sum(F(x,k,1),k,1,3)", "Sum(F(x,k,1),k,1,n)"]:
        cases.case("calliterators", ["n = 2", definition, f"h(x) = {call}", "u = h(2)"],
                   [setn("n", 4), reload, setn("n", 3), *history])
        cases.cases[-1]["track_live_labels"] = True

cases.write()
