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

The topics `spellings` and `lowercase` cover the other spellings of the
functions (`asind`, `arcsind`, `atan2d`, `NRoot`, `ncr` in any case) and
the commands of two numbers in any case (`mod`, `MOD`, ...).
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

# ------------------------------------------------------- other spellings
# The inverse functions that give an angle are read as `asind`, `acosd`,
# `atand` and as `arcsind`, `arccosd`, `arctand`; `atan2d` and `arctan2d`
# give the angle of a point; `NRoot` and `nroot` are the n-th root; `nCr`
# and `nPr` are read in any case, as the command of that name makes the
# same operation. The function table itself is case-sensitive: a spelling
# in another case is not a command and is refused. An alias prints as the
# name of its operation (`sin⁻¹`, `atan2d`, `nroot`, `nCr`).
def text_forms(labels, forms=FUNCTION_FORMS):
    """The text forms `forms` of each object of `labels`, under its label
    with the letter of the form in front: `ta1`, `sa1`, ... for `a1`."""
    return [
        f"{prefix}{label} = {form.format(u=label)}"
        for label in labels
        for prefix, form in forms
    ]


DEFINITION_AND_LATEX = [FUNCTION_FORMS[0], FUNCTION_FORMS[4], FUNCTION_FORMS[5]]
# The plain forms, which a vector prints in both (the LaTeX of a vector is
# its value in this kernel, its definition in the reference)
PLAIN = FUNCTION_FORMS[:2]


def rejects(lines):
    return [{"action": "reject", "line": line} for line in lines]


case("spellings", [
    "a = 0.3", "b = 0.5", "n1 = asind(a)", "n2 = acosd(b)", "n3 = atand(a + b)",
    "n4 = arcsind(a)", "n5 = arccosd(b)", "n6 = arctand(a + b)", "n7 = atan2d(a, b)",
    "n8 = NRoot(a, b)", "n9 = ncr(b, a)", "n10 = npr(b, a)",
], [])

# every spelling with a number; the angles in every text form
case("spellings", [
    "a1 = asind(0.5)", "a2 = acosd(0.5)", "a3 = atand(2)", "a4 = arcsind(0.5)",
    "a5 = arccosd(0.5)", "a6 = arctand(2)", "a7 = atan2d(1, 2)", "a8 = arctan2d(1, 2)",
    "r1 = NRoot(8, 3)", "r2 = nroot(8, 3)", "r3 = NRoot(8, 0.5)", "r4 = nroot(8, -3)",
    "c1 = ncr(5, 2)", "c2 = nCr(5, 2)", "c3 = NCR(5, 2)", "c4 = Ncr(5, 2)",
    "p1 = npr(5, 2)", "p2 = nPr(5, 2)", "p3 = NPR(5, 2)", "p4 = nPR(5, 2)",
] + text_forms([f"a{k}" for k in range(1, 9)])
     + text_forms([f"{g}{k}" for g in "rcp" for k in range(1, 5)], DEFINITION_AND_LATEX), [])

# a spelling in another case is neither a function nor a command, and a
# function of the table with another number of arguments is no command
case("spellings", ["a = 0.3", "b = 0.5"], rejects([
    "n1 = ASIND(a)", "n2 = Asind(a)", "n3 = aSind(a)", "n4 = ACOSD(a)", "n5 = Acosd(a)",
    "n6 = ATAND(a)", "n7 = Arctand(a)", "n8 = Arcsind(a)", "n9 = Arccosd(a)",
    "n10 = Atan2d(a, b)", "n11 = ATAN2D(a, b)", "n12 = Arctan2d(a, b)",
    "n13 = NROOT(a, 2)", "n14 = nRoot(a, 2)", "n15 = Nroot(8, 3)",
    "n16 = ASIND(a, a)", "n17 = asind(a, a)", "n18 = asind(a", "n19 = acosd()",
    "n20 = atand", "n21 = atan2d(a)", "n22 = atan2d(a, a, a)", "n23 = arctan2d(a)",
    "n24 = nroot(a)", "n25 = nroot(a, b, a)", "n26 = NRoot(a)", "n27 = NRoot(a, b, a)",
    "n28 = ncr(a)", "n29 = ncr(a, b, a)", "n30 = NCR(a)", "n31 = NCR(a, b, a)",
    "n32 = npr(a)", "n33 = npr(a, b, a)", "n34 = NPR(a)", "n35 = NCR(5, 2, 2)",
    "n36 = asind [ a ]", "n37 = NRoot [ a , 2 ]",
]))

# spaces (a space before a square bracket is no call); the square
# brackets the reference reads a call with are not supported by the kernel
case("spellings", [
    "a = 0.5", "b = 0.5", "n1 = asind ( a )", "n2 = atand( a )", "n3 = atan2d( a , b )",
    "n4 = NRoot( a , 2 )", "n5 = nroot( a , 2 )", "n6 = ncr( 5 , 2 )", "n7 = npr( 5 , 2 )",
    "n8 = arctan2d( a ,b )", "n9 = acosd ( 0.5 )",
] + text_forms([f"n{k}" for k in range(1, 10)]), [
    {"action": "reject", "line": "n10 = asind[a, a]"},
    {"action": "reject", "line": "n11 = NRoot[a]"},
    {"action": "reject", "line": "n12 = ncr[a]"},
])

# outside the domain: undefined, an angle at infinity, or a root of zero
case("spellings", [
    "n1 = asind(2)", "n2 = acosd(-2)", "n3 = atand(1/0)", "n4 = atan2d(0, 0)",
    "n5 = arcsind(-2)", "n6 = arccosd(2)", "n7 = arctand(0/0)", "n8 = arctan2d(0/0, 1)",
    "n9 = asind(1)", "n10 = acosd(1)", "n11 = atand(-1/0)", "n12 = atan2d(-1/0, -1/0)",
    "r1 = nroot(-8, 3)", "r2 = nroot(8, -3)", "r3 = nroot(8, 0)", "r4 = NRoot(-8, 3)",
    "r5 = nroot(0, 0)", "r6 = NRoot(0, 3)", "r7 = nroot(-8, 2)", "r8 = nroot(1/0, 2)",
    "c1 = ncr(2.5, 1)", "c2 = ncr(-1, 2)", "c3 = ncr(5, 7)", "c4 = NCR(-1, 2)", "c5 = ncr(5, 0)",
    "c6 = ncr(5, 5)", "c7 = ncr(1/0, 2)", "c8 = ncr(0/0, 2)",
    "p1 = npr(2.5, 1)", "p2 = npr(-1, 2)", "p3 = npr(5, 7)", "p4 = NPR(5, 0)", "p5 = npr(5, 5)",
    "p6 = npr(0, 0)", "p7 = ncr(0, 0)",
], [])

# inside a function of x; the degree inverses, `atan2d`, `NRoot`, `nCr`
# and `nPr` have no derivative rule in the reference (`Derivative`), so
# their derivative is undefined
case("spellings", ["b = 2"] + [
    "u1(x) = asind(x)", "u2(x) = acosd(x) + atand(x)", "u3(x) = atan2d(x, b)",
    "u4(x) = NRoot(x, b)", "u5(x) = ncr(x, b)", "u6(x) = npr(x, b)",
    "u7(x) = arctan2d(x, b)", "u8(x) = arcsind(x) - arccosd(x) - arctand(x)",
    "u9(x) = 2 asind(x) + asind(x)^2 / x - b^atand(x)",
    "u10(x) = nroot(x, 3) + x ncr(x, 2)",
    "d1 = Derivative(u1)", "d3 = Derivative(u3)", "d4 = Derivative(u4)",
    "d5 = Derivative(u5)", "d6 = Derivative(u6)", "d9 = Derivative(u9)",
] + text_forms([f"u{k}" for k in range(1, 11)])
     + text_forms([f"d{k}" for k in [1, 3, 4, 5, 6, 9]], DEFINITION_AND_LATEX), [])

# the values follow a number they read
case("spellings", [
    "a = 0.3", "b = 2", "n1 = asind(a)", "n2 = acosd(a)", "n3 = atand(a)", "n4 = arcsind(a)",
    "n5 = arccosd(a)", "n6 = arctand(a)", "n7 = atan2d(a, b)", "n8 = arctan2d(a, b)",
    "n9 = NRoot(a, 3)", "n10 = nroot(a, 3)", "n11 = ncr(5, a)", "n12 = NCR(5, a)",
    "n13 = npr(5, a)", "n14 = npr(a, 2)", "n15 = asind(a - 2)", "n16 = atan2d(a - 1, b)",
    "u1(x) = asind(x) + atan2d(x, b)", "d1 = Derivative(u1)",
] + text_forms([f"n{k}" for k in range(1, 17)] + ["u1", "d1"]), [
    {"action": "set_number", "label": "a", "value": 0.5},
    {"action": "set_number", "label": "a", "value": 2.5},
    {"action": "set_number", "label": "b", "value": -3},
])

# a name shadowed by an object: `ncr`, `npr` and `NCR` are ordinary
# labels (the spellings of the function table, such as `nCr`, are
# reserved: `asind = 3` is renamed, which the harness cannot record)
case("spellings", [
    "a = 0.3", "b = 0.5", "ncr = 7", "NCR = 2", "npr = 3",
    "n1 = ncr(a, b)", "n2 = NCR(a, b)", "n3 = npr(a, b)", "n4 = ncr(a)",
    "n5 = ncr(5, 2)", "n6 = asind(a)", "n7 = NRoot(a, b)", "n8 = nCr(a, b)", "n9 = nPr(a, b)",
    "n10 = ncr(1, 2)",
] + text_forms([f"n{k}" for k in range(1, 11) if k not in (1, 2, 3, 5, 10)])
     + text_forms(["n1", "n2", "n3", "n5", "n10"], PLAIN), [
    {"action": "set_number", "label": "ncr", "value": 4},
    # three arguments make a 3D point, which the headless app cannot build
    {"action": "reject", "line": "n11 = ncr(a, b, a)"},
])

# ------------------------------------------------------- commands in any case
# `Mod`, `Div`, `GCD`, `LCM`, `Max` and `Min` are commands, which the
# reference reads by their lowercased name: any case is the same command
# and prints as its own name. An object of that name shadows the command,
# as with any call.
case("lowercase", [
    "a = 3", "b = 5", "n1 = mod(a, b)", "n2 = div(a, a)", "n3 = gcd(a, b)", "n4 = lcm(a, b)",
    "n5 = max(a, b)", "n6 = min(a, b)",
], [])

LOWER = ["mod", "div", "gcd", "lcm", "max", "min"]
CAMEL = ["Mod", "Div", "GCD", "LCM", "Max", "Min"]
OTHER = ["MOD", "MoD", "GcD", "lCm", "mAX", "MiN", "mIn", "DIV", "MIN", "Div", "Max", "Min"]

# with a number, and in every other case
case("lowercase", ["a = 3", "b = 5"] + [
    f"n{k} = {name}(7, 3)" for k, name in enumerate(LOWER, 1)
] + [
    f"m{k} = {name}(7, 3)" for k, name in enumerate(CAMEL, 1)
] + [
    f"c{k} = {name}(a, b)" for k, name in enumerate(OTHER, 1)
] + text_forms([f"n{k}" for k in range(1, 7)] + [f"m{k}" for k in range(1, 7)]
                  + [f"c{k}" for k in range(1, 13)]), [])

# wrong number of arguments, and a command of `x`, which is refused
case("lowercase", ["a = 3", "b = 5"], rejects([
    "n1 = mod(a)", "n2 = mod(a, b, a)", "n3 = div(a)", "n4 = div(a, b, a)",
    "n5 = gcd(a)", "n6 = gcd(a, b, a)", "n7 = lcm(a)", "n8 = lcm(a, b, a)",
    "n9 = max(a)", "n10 = max(a, b, a)", "n11 = min(a)", "n12 = min(a, b, a)",
    "n13 = MOD(a, b, a)", "n14 = Max(a, b, a)", "n15 = mod()", "n16 = mod(a,",
    "n17 = mod", "n18 = mod [ a , b ]", "n19 = MOD [ a , b ]", "n20 = max [ a , b ]",
    "u1(x) = mod(x, a)", "u2(x) = max(x, a)", "u3(x) = MOD(x, 1, 2)",
]))

# spaces inside the brackets; a space between the command and its
# bracket is no call, and the square brackets the reference reads a call
# with are not supported by the kernel
case("lowercase", [
    "a = 3", "b = 5", "n1 = div( a ,b )", "n2 = gcd( a , b )", "n3 = min( a ,b )",
    "n4 = Max( a , b )", "n5 = mod(7, 3)", "n6 = MOD( a , b )", "n7 = lcm( a ,b )",
] + text_forms([f"n{k}" for k in range(1, 8)]), rejects([
    "n8 = mod ( a , b )", "n9 = max (a, b)", "n10 = lcm ( a , b )", "n11 = MOD ( a , b )",
    "n12 = Max (7, 3)",
]))

# the list forms in any case. This kernel reads `Mod` and `Div` of two
# lists as element-wise operations, which the reference refuses, and the
# reference prints the definition of a list command (`Min({a, b})`) where
# this kernel prints the value, so only the values are recorded.
case("lowercase", [
    "a = 3", "b = 5", "l1 = {a, b}", "l2 = {1, 2}",
    "n1 = min({a, b})", "n2 = MIN({a, b})", "n3 = Max(l1, l2)", "n4 = max(l1, l2)",
    "n5 = GCD(l1)", "n6 = gcd(l1)", "n7 = LCM({a, b})", "n8 = lcm({a, b})",
    "n9 = gcd({12, 18, 30})", "n10 = lcm({4, 6, 10})", "n11 = min({5, 2, 8})",
    "n12 = Max({5, 2, 8}, {1, 2, 3})",
] + text_forms([f"n{k}" for k in range(1, 13)], [FUNCTION_FORMS[1]]), [
    {"action": "set_number", "label": "a", "value": 7},
] + rejects([
    "n15 = min(l1, 2)", "n16 = gcd({a, b}, {a, b})",
]))

# a name shadowed by an object: the object of exactly that name wins
case("lowercase", [
    "mod = 3", "max = 4", "Min = 6", "gcd = 1", "a = 5", "b = 7",
    "n1 = mod(5)", "n2 = mod(a)", "v1 = mod(a, b)", "v2 = max(a, b)", "v3 = Min(a, b)",
    "n3 = Max(a, b)", "n4 = MAX(a, b)", "n5 = gcd(a, b)", "n6 = GCD(a, b)",
    "n7 = mod(a, b)", "n8 = MOD(a, b)", "n9 = Mod(a, b)", "n10 = Div(a, b)", "n11 = DIV(a, b)",
    "n12 = div(a, b)", "n13 = LCM(a, b)", "n14 = lcm(a, b)", "n15 = min(2, 3)", "n16 = Min(2, 3)",
    "v4 = max(7, 3)", "v5 = gcd(7, 3)",
] + text_forms([f"n{k}" for k in range(1, 17) if k not in (5, 7, 16)])
     + text_forms(["n5", "n7", "n16"] + [f"v{k}" for k in range(1, 6)], PLAIN), [
    {"action": "set_number", "label": "mod", "value": 2},
    {"action": "set_number", "label": "max", "value": 9},
])

# a name shadowed by a user function: the function of exactly that name
# wins, and takes its first argument when several are given
# (`FunctionParser.makeFunctionNode`); the same name in another case is
# the command, which refuses one argument
case("lowercase", [
    "a = 3", "b = 5", "Mod(x) = x^2", "gcd(x) = x * 2", "MAX(x) = x^2", "min(x) = x + 1",
    "Div(x) = x - 1", "LCM(x) = x / 2",
    "n1 = Mod(b)", "n4 = gcd(b)", "n6 = MAX(b)", "n8 = min(b)", "n10 = Div(b)", "n12 = LCM(b)",
    "n14 = Mod(Mod(b))", "n15 = max(Mod(b), 2)", "n16 = max(b, a)", "n17 = Min(2, 3)",
    "n18 = Div(Mod(b), 2)", "n19 = mod(gcd(b), 3)", "n20 = MOD(3, 2)", "n21 = lcm(MAX(b), 2)",
    "n22 = GCD(min(b), 2)", "n23 = Mod(b, a)", "n24 = min(2, 3)",
    "v1 = max(b, a)", "v2 = Min(b, a)",
] + text_forms([f"n{k}" for k in range(1, 25) if k not in (2, 3, 5, 7, 9, 11, 13)]
                + ["v1", "v2", "Mod", "gcd", "MAX", "min", "Div", "LCM"]), [
    {"action": "set_number", "label": "b", "value": 0.5},
] + rejects([
    "n2 = mod(b)", "n3 = MOD(b)", "n5 = GCD(b)", "n7 = max(b)", "n9 = Min(b)", "n11 = div(b)",
    "n13 = lcm(b)", "u1 = Mod()",
]))

# the values follow the numbers they read, with their text in every form
case("lowercase", [
    "a = 3.5", "b = -2", "n1 = mod(a, b)", "n2 = div(a, b)", "n3 = gcd(a, b)", "n4 = lcm(a, b)",
    "n5 = max(a, b)", "n6 = min(a, b)", "m1 = MOD(a, b)", "m2 = Div(a, b)", "m3 = GcD(a, b)",
    "m4 = lCm(a, b)", "m5 = mAx(a, b)", "m6 = mIn(a, b)",
] + text_forms([f"n{k}" for k in range(1, 7)] + [f"m{k}" for k in range(1, 7)]), [
    {"action": "set_number", "label": "a", "value": 17.5},
    {"action": "set_number", "label": "b", "value": -12.25},
    {"action": "set_number", "label": "b", "value": 0},
    {"action": "set_number", "label": "a", "value": -0.5},
])

cases.write()
