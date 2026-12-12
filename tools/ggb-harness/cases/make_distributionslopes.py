"""`NDerivative` and `Tangent` of the distribution functions of `x`: the
no-CAS rules differentiate the tree each `Algo*DF` builds
(`Function.getDerivativeNoCAS`).
"""

from caselib import Cases, setn

cases = Cases("distributionslopes")


def family(topic, params, call, at, steps):
    """`call` names the command with its parameters; the cumulative form
    and the density form, their derivatives and a tangent of each."""
    cases.case(topic, params + [
        f"f = {call}, x)",
        "g = NDerivative(f)",
        f"t = Tangent({at[0]}, f)",
        f"a = g({at[0]})",
        f"h = {call}, x, false)",
        "k = NDerivative(h)",
        f"u = Tangent({at[1]}, h)",
        f"b = k({at[1]})",
    ], steps)


family("normal", ["m = 0", "s = 1"], "Normal(m, s", (1, -0.5),
       [setn("m", 1), setn("s", 2), setn("s", -1)])
family("exponential", ["l = 2"], "Exponential(l", (1, 0.5),
       [setn("l", 0.5)])
family("cauchy", ["m = 0", "s = 1"], "Cauchy(m, s", (1, 2),
       [setn("m", -1), setn("s", 0.5)])
family("logistic", ["m = 0", "s = 1"], "Logistic(m, s", (1, -2),
       [setn("m", 2), setn("s", -0.5)])
family("lognormal", ["m = 0", "s = 1"], "LogNormal(m, s", (1, 2),
       [setn("m", 0.5), setn("s", 0.5)])
family("weibull", ["m = 2", "s = 1"], "Weibull(m, s", (1, 0.5),
       [setn("m", 3), setn("s", 2)])
family("gamma", ["m = 2", "s = 1"], "Gamma(m, s", (1, 3),
       [setn("m", 3), setn("s", 0.5)])
family("chisquared", ["m = 3"], "ChiSquared(m", (1, 2),
       [setn("m", 5)])
family("erlang", ["m = 2", "s = 1"], "Erlang(m, s", (1, 2),
       [setn("m", 3), setn("s", 2)])
family("student", ["m = 3"], "TDistribution(m", (1, -1),
       [setn("m", 5)])
family("fisher", ["m = 3", "s = 4"], "FDistribution(m, s", (1, 2),
       [setn("m", 5), setn("s", 2)])

cases.write()
