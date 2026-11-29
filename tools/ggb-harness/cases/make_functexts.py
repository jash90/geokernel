#!/usr/bin/env python3
"""Writes cases/functexts.json: the text of expressions that call functions.

Every function the kernel parses, in the six text forms of `Text`,
`FormulaText` and `LaTeX`: plain and not substituted (`Text(n, false)`,
`FormulaText(n, false)`), plain with the values (`Text(n, true)`,
`FormulaText(n, true)`), and LaTeX with the name (`FormulaText(n, false, true)`)
and without (`LaTeX(n, false)`).

A function is called with a name, a number, a sum, a product, a negative
argument and a nested call; it stands as a factor (`2 sin(a)`, `sin(a) b`),
as the base of a power (`sin(a)^2`, `sin(a)^(-1)`), as an exponent
(`b^sin(a)`), as a summand and in a quotient; and it is the body of a
function of `x`, alone and combined (`w(x) = x sin(x) + sin(x)^2 / x - b^sin(x)`).
`random()` is left out: its value cannot be recorded. The arguments are
chosen so that every value is defined, as an object that is undefined when
it is created gets no label in GeoGebra.
"""

from caselib import Cases

cases = Cases("functexts")
case = cases.case

STANDARD = ["a = 3", "b = 5", "c = -4"]
# `asin`, `acos`, `atanh` and their `^-1` spellings are defined between
# -1 and 1 only; `c = -0.2` makes `-c` positive as `-4` does above.
SMALL = ["a = 0.3", "b = 0.5", "c = -0.2"]
POINTS = ["A = (3, 4)", "B = (1, 2)"]

# The six forms of a number `n{k}`.
NUMBER_FORMS = [
    ("t", "Text(n{k}, false)"),
    ("s", "Text(n{k}, true)"),
    ("p", "FormulaText(n{k}, false)"),
    ("q", "FormulaText(n{k}, true)"),
    ("l", "FormulaText(n{k}, false, true)"),
    ("f", "LaTeX(n{k}, false)"),
]
# The forms of a function `{u}` of `x`: its definition in plain text and in
# LaTeX, and the same with the values of the free numbers.
FUNCTION_FORMS = [
    ("t", "Text({u}, false)"),
    ("s", "Text({u}, true)"),
    ("p", "FormulaText({u}, false)"),
    ("q", "FormulaText({u}, true)"),
    ("l", "FormulaText({u}, false, true)"),
    ("f", "LaTeX({u}, false)"),
]


def record(topic, prelude, numbers, functions=()):
    """A case of the expressions `numbers`, each `n{k}`, and of the
    functions of `x` `functions` (`(label, definition)`), with their forms."""
    script = list(prelude)
    script += [f"n{k} = {text}" for k, text in enumerate(numbers)]
    for prefix, form in NUMBER_FORMS:
        script += [f"{prefix}{k} = {form.format(k=k)}" for k in range(len(numbers))]
    for label, definition in functions:
        script.append(definition)
    for prefix, form in FUNCTION_FORMS:
        script += [f"{prefix}{label} = {form.format(u=label)}" for label, _ in functions]
    case(topic, script, [])


def call(name, *more):
    """`name(arg, more...)` around its first argument."""
    return lambda arg: f"{name}({', '.join((arg, *more))})"


def factorial(arg):
    """`arg!`; a sum or a product keeps its brackets."""
    plain = arg.isidentifier() or arg.replace(".", "").isdigit()
    return f"{arg}!" if plain else f"({arg})!"


def pattern(topic, invoke, prelude=STANDARD, number="2", nested=None,
            exponent="b^{}", product="x {}", quotient="{c} / b", functions=True):
    """One function in every aspect: `invoke(arg)` is its call with the
    argument `arg`, `number` its number argument, `nested` its nested call
    (by default the function of itself), `exponent` a power with the call as
    its exponent, `quotient` a quotient with it, and `product` a product of
    `x` and the call. With `functions` the call is also the body of the
    functions `u0` and `w0` of `x`."""
    c = invoke("a")
    numbers = [
        invoke("a"), invoke(number), invoke("a + b"), invoke("a b"),
        invoke("-c"), nested or invoke(c),
    ]
    numbers += [
        f"2 {c}", f"{c} b", f"{c}^2", f"{c}^(-1)", exponent.format(c),
        f"a + {c}", quotient.format(c=c),
    ]
    x = invoke("x")
    bodies = [
        ("u0", f"u0(x) = {x}"),
        ("w0", f"w0(x) = {product.format(x)} + {x}^2 / x - {exponent.format(x)}"),
    ] if functions else []
    record(topic, prelude, numbers, bodies)


# ------------------------------------------------------- trigonometric
for name in ["sin", "cos", "tan", "csc", "sec", "cot"]:
    pattern("trig", call(name))

# ------------------------------------------------------- hyperbolic
for name in ["sinh", "cosh", "tanh", "csch", "sech", "coth"]:
    pattern("hyperbolic", call(name))

# ------------------------------------------------------- inverse
pattern("inverse", call("atan"))
pattern("inverse", call("asinh"))
pattern("inverse", call("acosh"))
pattern("inverse", call("atanh"), SMALL, "0.5")
# `acos(acos(a))` is undefined: the outer function takes the sine of `a`
pattern("inverse", call("acos"), SMALL, "0.5", nested="acos(sin(a))")
pattern("inverse", call("asin"), SMALL, "0.5")

# ------------------------------------------------------- degrees
# `sin^-1(x)` is the inverse function in degrees (`asind`), and so on. The
# nested call takes an argument in the domain of each; `cosh^-1(a) / b` is
# read as `cosh^-1(a / b)`, undefined for `a < b`, like every `f^-1(a) / b`.
for name, prelude, number, nested, quotient in [
    ("sin", SMALL, "0.5", "sin^-1(sin(a))", None),
    ("cos", SMALL, "0.5", "cos^-1(sin(a))", None),
    ("tan", STANDARD, "2", "tan^-1(sin(a))", None),
    ("sinh", STANDARD, "2", "sinh^-1(sin(a))", None),
    ("cosh", STANDARD, "2", "cosh^-1(cosh(a))", "cosh^-1(b) / a"),
    ("tanh", SMALL, "0.5", "tanh^-1(sin(a))", None),
]:
    pattern("degrees", call(f"{name}^-1"), prelude, number, nested=nested,
            exponent="b^({})", quotient=quotient or "{c} / b")

# The inverse of a reciprocal: `sec^-1(x)` is `acos(1/x)`. Only the call
# with a name is defined for every one of them, so they take that and the
# contexts around it.
for name, prelude in [
    ("csc", STANDARD), ("sech", SMALL), ("csch", STANDARD),
    ("coth", STANDARD), ("cot", STANDARD), ("sec", STANDARD),
]:
    c = f"{name}^-1(a)"
    record("degrees", prelude, [
        c, f"2 {c}", f"{c} b", f"{c}^2", f"a + {c}",
    ])

# ------------------------------------------------------- roots
pattern("roots", call("sqrt"))
pattern("roots", call("cbrt"))
# `nroot(x, n)` is the n-th root of `x`
pattern("roots", call("nroot", "b"), exponent="b^({})")

# ------------------------------------------------------- rounding
pattern("rounding", call("abs"))
pattern("rounding", call("sgn"))
pattern("rounding", call("floor"))
pattern("rounding", call("ceil"))
pattern("rounding", call("round"))
# `round(x, n)` rounds `x` to `n` digits
pattern("rounding", call("round", "2"), exponent="b^({})")

# ------------------------------------------------------- logarithms
pattern("logarithms", call("ln"))
pattern("logarithms", call("lg"))
pattern("logarithms", call("ld"))
# `log(b, x)` and `ln(b, x)` are the logarithm of `x` to the base `b`
pattern("logarithms", call("log", "b"))
pattern("logarithms", call("ln", "b"))

# ------------------------------------------------------- exponential
pattern("exponential", call("exp"))

# ------------------------------------------------------- gamma
pattern("gamma", call("gamma"))

# ------------------------------------------------------- factorial
pattern("factorial", factorial, nested="(a!)!", exponent="b^({})",
        product="{} x")

# ------------------------------------------------------- coordinates
for name in ["x", "y"]:
    c = f"{name}(A)"
    record("coordinates", STANDARD + POINTS, [
        c, f"{name}((2, 3))", f"{name}(A + B)", f"{name}(2 A)", f"{name}(-A)",
        "x(A) + y(B)",
        f"2 {c}", f"{c} b", f"{c}^2", f"{c}^(-1)", f"b^({c})", f"a + {c}",
        f"{c} / b",
    ], [
        ("u0", f"u0(x) = {c}"),
        ("w0", f"w0(x) = {c} x + {c}^2 / x - b^({c})"),
    ])

# ------------------------------------------------------- two arguments
pattern("twoargs", call("atan2", "b"))
# the commands of two numbers; `Div(a, a)`, `nCr(b, a)` and `nPr(b, a)` are
# not 0, so their reciprocals are defined. A command of `x` is no function
# (`Mod(x, b)` is refused), so these take no functions of `x`.
COMMAND = {"exponent": "b^({})", "functions": False}
pattern("twoargs", call("Mod", "b"), **COMMAND)
pattern("twoargs", call("Div", "a"), **COMMAND)
pattern("twoargs", call("GCD", "b"), **COMMAND)
pattern("twoargs", call("LCM", "b"), **COMMAND)
pattern("twoargs", call("Max", "b"), **COMMAND)
pattern("twoargs", call("Min", "b"), **COMMAND)
pattern("twoargs", lambda arg: f"nCr(b, {arg})", **COMMAND)
pattern("twoargs", lambda arg: f"nPr(b, {arg})", **COMMAND)
pattern("twoargs", call("CommonDenominator", "b"), **COMMAND)

# ------------------------------------------------------- other spellings
# An alias prints as its canonical name. The spellings the kernel does not
# read are in cases/reference/functexts.json.
record("aliases", STANDARD, [
    "cosec(a)", "cotan(a)", "arctan(a)", "arsinh(a)", "arcsinh(a)",
    "arcosh(a)", "arccosh(a)", "cosech(a)", "cotanh(a)", "sign(a)",
    "log(a)", "log10(a)", "log2(a)", "arctan2(a, b)", "ln(b, a)",
])
record("aliases", SMALL, ["arcsin(a)", "arccos(a)", "artanh(a)", "arctanh(a)"])

# ------------------------------------------------------- mixed
# What the functions inherit from `powerString`, `trigPowerString`,
# `multiplyString` and the factorial: where the brackets go around a
# function, and what a function of another one prints like.
MIXED = [
    "exp(a)^exp(b)", "exp(a^b)", "exp(exp(a))", "exp(a)^2", "2 exp(a)",
    "exp(a) b", "a + exp(a)", "exp(a) / b", "ln(exp(a))", "exp(ln(a))",
    "sin(exp(a))", "exp(sin(a))",
    "sin(a)^3", "sin(a)^10", "sin(a)^1", "sin(a)^0", "sin(a)^(1 / 2)",
    "sin(a)^(1 + 1)", "sin(a)^(2.5)", "sin(cos(a))^2", "sin(a b)^2",
    "2 sin(a)^2", "a^sin(a)^2", "tan(a)^b", "cosh(a)^2", "coth(a)^2",
    "atan(a)^2", "asinh(a)^2", "abs(a)^2", "floor(a)^2", "sgn(a)^2",
    "ln(a)^2", "gamma(a)^2", "round(a)^2", "cbrt(a)^2", "x(A)^2",
    "a!^2", "(a!)^2", "a^(a!)", "(a + b)!", "a + b!", "-a!",
    "2 a!", "a! b", "a! / b", "a + a!", "sin(a)!", "abs(a)!", "exp(a)!",
    "sqrt(a)!", "(a!)!", "a!^(a!)",
    "x(A + B)", "x(2 A)", "x((1, 2))", "x(-A)", "x(A) y(B)", "a^(x(A))",
    "x(A)^(-1)", "x(A) / b", "b^(x(A))",
    "nroot(a, b)^2", "a^nroot(a, b)", "2 nroot(a, b)", "nroot(a, b) / b",
    "nroot(a + b, 2)", "nroot(a, b)^(-1)", "a + nroot(a, b)",
    "abs(a + b)", "abs(-a)", "abs(a b)", "abs(2)", "abs(sin(a))",
    "ln(abs(a))", "ln(abs(a + b))", "ln(abs(-a))", "exp(abs(a))",
    "sgn(a + b)", "sgn(-a)", "floor(a + b)", "ceil(a b)", "round(a + b)",
    "round(-a, 2)", "round(a b, 2)", "round(a + b, 2)",
    "log(b, a + b)", "log(b, -c)", "log(b, 2)", "log(b, a b)", "log(b, log(b, a))",
    "atan2(a + b, b)", "atan2(-c, b)", "atan2(2, b)", "atan2(a b, b)",
    "gamma(a + b)", "gamma(-c)", "gamma(2)", "gamma(a b)",
    "sqrt(a + b)", "sqrt(-c)", "sqrt(2)", "sqrt(a b)", "sqrt(sin(a))",
    "exp(a + b)", "exp(-c)", "exp(2)", "exp(a b)",
    # the base printed with a minus, and a power to 1
    "c^2", "c^b", "a^1", "a^(b - b + 1)",
    # a command, a condition and a user function inside a power
    "Distance(A, B)^2", "b^Distance(A, B)", "Distance(A, B)!",
    "2 Distance(A, B)", "Distance(A, B) / b", "a + Distance(A, B)",
    "a^If(b > 0, 2, 3)", "(If(b > 0, 2, 3))^2",
    # a negative literal exponent, and the power written at the function
    "a^(-2)", "a^-2", "sin^2(a)", "sin²(a)", "2 * sin(a)", "sin(a) * b",
]
for first in range(0, len(MIXED), 13):
    some = MIXED[first:first + 13]
    needs_points = any("(A" in text or " A" in text for text in some)
    record("mixed", STANDARD + (POINTS if needs_points else []), some)

record("mixed", STANDARD + ["g(x) = x^2"], [
    "a^g(b)", "g(a)^2", "2 g(a)", "g(a) + 1", "g(a + b)", "g(g(a))", "g(a)!",
    "g(a) b", "g(a) / b",
])
# A definition with the values of its numbers in it: `c` is -4, so its power
# bases start with a minus.
record("mixed", STANDARD, [], [
    ("u0", "u0(x) = c^x + c x + x^c + c"),
    ("w0", "w0(x) = c^sin(x) + sin(c)^2 + exp(c)"),
])
record("mixed", STANDARD + POINTS, [], [
    ("u0", "u0(x) = x(A)^2 + x(A) x + b^(x(A))"),
    ("w0", "w0(x) = x(-A) x + 2 y(B) - y(A)^2"),
])

cases.write()
