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
the commands of two numbers in any case (`mod`, `MOD`, ...). The topics
`special`, `integrals`, `polygamma`, `beta`, `incomplete` and `betainc`
cover the special functions (`erf`, `psi`, `Dirac`, `Heaviside`, the
integrals, `polygamma`, `beta`, the incomplete gamma and beta functions);
`derivatives` their derivatives without the CAS. `zeta` and `LambertW` are
in cases/reference/functexts.json.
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

# ------------------------------------------------------- special functions
# The functions of the parser's table that commons-math computes
# (`erf`, `psi`, `polygamma`, `beta`, `gamma(a, x)`, `gammaRegularized`,
# the incomplete beta functions) and the integrals of `MyMath2`.
# `Derivative` needs the CAS (it is undefined in the headless reference),
# so the derivatives are recorded as `NDerivative`, `Tangent` and `Slope`.
pattern("special", call("erf"))
pattern("special", call("psi"))
# `Dirac(0)` is infinite and `Dirac(x)` zero elsewhere
pattern("special", call("Dirac"), number="0")
pattern("special", call("Heaviside"))
pattern("integrals", call("sinIntegral"))
pattern("integrals", call("cosIntegral"))
pattern("integrals", call("expIntegral"))

# the order of `polygamma` is cut to an integer and selects `digamma` (0)
# or `trigamma` (1); every other order is undefined
pattern("polygamma", lambda arg: f"polygamma(1, {arg})")
pattern("polygamma", lambda arg: f"polygamma(0, {arg})")
case("polygamma", [
    "g1 = polygamma(0, 2)", "g2 = polygamma(1, 2)", "g3 = polygamma(1.5, 2)", "g4 = polygamma(-1, 2)",
    "g5 = polygamma(3, 2)", "g6 = polygamma(0/0, 2)", "g7 = polygamma(2, 2)", "g8 = polygamma(-0.5, 2)",
    "g9 = polygamma(1/0, 2)", "g10 = polygamma(-1/0, 2)", "g11 = polygamma(10^10, 2)",
    "g12 = polygamma(-10^10, 2)", "g13 = polygamma(true, 2)", "g14 = polygamma(1, 0.5)",
    "g15 = polygamma(0, 0.5)", "g16 = polygamma(1, 49)", "g17 = polygamma(0, 48.5)",
    "g18 = polygamma(1, 48.5)", "g19 = polygamma(1, -0.5)", "g20 = polygamma(0, -1.5)",
    "g21 = polygamma(1, 3)", "g22 = polygamma(1, psi(2))",
] + text_forms([f"g{k}" for k in range(1, 23)]), [
    {"action": "reject", "line": "h1 = polygamma(2)"},
    {"action": "reject", "line": "h2 = polygamma(2, 3, 4)"},
    {"action": "reject", "line": "h3 = Polygamma(1, 2)"},
    {"action": "reject", "line": "h4 = polygamma(1, (1, 2))"},
])

# outside the domain: undefined, or infinite at a pole
case("special", [
    "n1 = erf(1/0)", "n2 = erf(-1/0)", "n3 = erf(0/0)", "n4 = erf(45)", "n5 = erf(-45)",
    "n6 = erf(20)", "n7 = erf(-20)", "n8 = erf(39)", "n9 = erf(0.9)", "n10 = erf(2)",
    "n11 = psi(0)", "n12 = psi(-1)", "n13 = psi(-2)", "n14 = psi(1/0)", "n15 = psi(0/0)",
    "n16 = psi(-1/0)", "n17 = psi(-0.5)", "n18 = psi(49)", "n19 = psi(48.5)", "n20 = psi(-2.5)",
    "n21 = Dirac(0)", "n22 = Dirac(0/0)", "n23 = Dirac(1/0)", "n24 = Dirac(-1/0)",
    "n25 = Heaviside(0)", "n26 = Heaviside(0/0)", "n27 = Heaviside(-1/0)", "n28 = Heaviside(1/0)",
    "n29 = psi(true)", "n30 = Dirac(30°)",
], [])
case("integrals", [
    "n1 = sinIntegral(0)", "n2 = sinIntegral(-1)", "n3 = sinIntegral(5)", "n4 = sinIntegral(1/0)",
    "n5 = sinIntegral(-1/0)", "n6 = sinIntegral(2)", "n7 = sinIntegral(2.5)", "n8 = sinIntegral(3/2)",
    "n9 = cosIntegral(0)", "n10 = cosIntegral(-1)", "n11 = cosIntegral(5)", "n12 = cosIntegral(1/0)",
    "n13 = cosIntegral(2)", "n14 = cosIntegral(1)", "n15 = cosIntegral(0.5)", "n16 = cosIntegral(3/2)",
    "n17 = expIntegral(0)", "n18 = expIntegral(-1)", "n19 = expIntegral(-5)", "n20 = expIntegral(1/0)",
    "n21 = expIntegral(-1/0)", "n22 = expIntegral(5)", "n23 = expIntegral(50)", "n24 = expIntegral(-50)",
    "n25 = expIntegral(1)", "n26 = expIntegral(0.5)", "n27 = expIntegral(3/2)",
], [])

# the binary functions: `beta(a, b)`, `gamma(a, x)` and `gammaRegularized(a, x)`
pattern("beta", call("beta", "b"))
pattern("incomplete", call("gamma", "b"))
pattern("incomplete", call("gammaRegularized", "b"))
case("incomplete", [
    "b1 = beta(0, 1)", "b2 = beta(1, 0)", "b3 = beta(-2, 3)", "b4 = beta(2, -3)", "b5 = beta(0.5, 0.5)",
    "b6 = beta(-1.1, -3.1)", "b7 = beta(1/0, 2)", "b8 = beta(1, 1/0)", "b9 = beta(1/0, 1/0)",
    "b10 = beta(0/0, 1)", "b11 = beta(2, 1/0)", "b12 = beta(-0.5, 3)", "b13 = beta(170, 3)",
    "b14 = beta(2, 100)", "b15 = beta(0.01, 0.01)",
    "g1 = gamma(2, 0)", "g2 = gamma(-1, 1)", "g3 = gamma(0, 1)", "g4 = gamma(2, -1)", "g5 = gamma(1/0, 1)",
    "g6 = gamma(2, 1/0)", "g7 = gamma(0.5, 1)", "g8 = gamma(-0.5, 1)", "g9 = gamma(170, 2)",
    "g10 = gamma(100, 100)", "g11 = gamma(2, 200)", "g12 = gamma(0/0, 1)", "g13 = gamma(2, 0/0)",
    "g14 = gamma(10, 0.5)", "g15 = gamma(1, 1)", "g16 = gamma(3, 3)",
    "r1 = gammaRegularized(-1, 1)", "r2 = gammaRegularized(0, 1)", "r3 = gammaRegularized(2, -1)",
    "r4 = gammaRegularized(1/0, 1)", "r5 = gammaRegularized(2, 1/0)", "r6 = gammaRegularized(0.5, 1)",
    "r7 = gammaRegularized(-0.5, 1)", "r8 = gammaRegularized(100, 100)", "r9 = gammaRegularized(0/0, 1)",
    "r10 = gammaRegularized(2, 0/0)", "r11 = gammaRegularized(10, 0.5)", "r12 = gammaRegularized(1, 1)",
    "r13 = gammaRegularized(0.1, 0.1)", "r14 = gammaRegularized(1000, 1000)", "r15 = gammaRegularized(1, 0)",
], [])

# the functions of three arguments: the incomplete beta function and its
# regularized form, read as `betaRegularized` or `ibeta`
def ternary(topic, name, nested=None):
    """A function of three arguments in every aspect: the first one varies
    as in `pattern`, the second is `b` and the third is `0.5`."""
    invoke = lambda arg: f"{name}({arg}, b, 0.5)"
    c = invoke("a")
    numbers = [
        invoke("a"), invoke("2"), invoke("a + b"), invoke("a b"), invoke("-c"),
        nested or f"{name}(a, b, beta(2, 2))",
        f"2 {c}", f"{c} b", f"{c}^2", f"{c}^(-1)", f"b^{c}", f"a + {c}", f"{c} / b",
    ]
    x = invoke("x")
    bodies = [
        ("u0", f"u0(x) = {x}"),
        ("w0", f"w0(x) = x {x} + {x}^2 / x - b^{x}"),
    ]
    record(topic, STANDARD, numbers, bodies)


ternary("betainc", "beta")
ternary("betainc", "betaRegularized")
ternary("betainc", "ibeta", nested="ibeta(3, beta(2, 2), 0.5)")
case("betainc", [
    "b1 = beta(2, 3, 2)", "b2 = beta(2, 3, -1)", "b3 = beta(-2, 3, 0.5)", "b4 = beta(0, 3, 0.5)",
    "b5 = beta(2, 0, 0.5)", "b6 = beta(2, 3, 0)", "b7 = beta(2, 3, 1)", "b8 = beta(2, 3, 1/0)",
    "b9 = beta(2, 3, 0/0)", "b10 = beta(1/0, 3, 0.5)", "b11 = beta(2, 1/0, 0.5)",
    "b12 = beta(0/0, 3, 0.5)", "b13 = beta(170, 3, 0.5)", "b14 = beta(0.01, 0.01, 0.5)",
    "b15 = beta(2, 3, 0.25)", "b16 = beta(2, 3, 0.75)", "b17 = beta(100, 100, 0.5)",
    "b18 = beta(0.5, 0.5, 0.5)", "b19 = beta(5, 2, 0.1)", "b20 = beta(2, 5, 0.9)",
    "r1 = betaRegularized(2, 3, 2)", "r2 = betaRegularized(2, 3, -1)", "r3 = betaRegularized(-2, 3, 0.5)",
    "r4 = betaRegularized(0, 3, 0.5)", "r5 = betaRegularized(2, 0, 0.5)", "r6 = betaRegularized(2, 3, 0)",
    "r7 = betaRegularized(2, 3, 1)", "r8 = betaRegularized(2, 3, 1/0)", "r9 = betaRegularized(2, 3, 0/0)",
    "r10 = betaRegularized(1/0, 3, 0.5)", "r11 = betaRegularized(0/0, 3, 0.5)",
    "r12 = betaRegularized(0.01, 0.01, 0.5)", "r13 = betaRegularized(100, 100, 0.5)",
    "r14 = betaRegularized(0.5, 0.5, 0.5)", "r15 = betaRegularized(5, 2, 0.1)",
    "r16 = betaRegularized(2, 5, 0.9)", "r17 = ibeta(2, 3, 0)", "r18 = ibeta(2, 3, 1)",
    "r19 = betaRegularized(170, 3, 0.5)", "r20 = betaRegularized(1000, 2, 0.5)",
    "t1 = Text(b1, true)", "t2 = Text(r6, true)", "t3 = Text(r7, true)",
], [])

# `gamma(a, b, x)` is the `Gamma` distribution: the function table has
# `gamma` of one or two arguments only, so three make the command. The
# command in any other case than `gamma` is not read by this kernel.
case("incomplete", [
    "a = 2", "b = 3", "c = 1", "n1 = gamma(a, b, c)", "n2 = gamma(a, b, c, true)",
    "n3 = gamma(a, b, c, false)",
    "u1(x) = gamma(a, b, x)", "u2(x) = gamma(a, b, x, true)",
    "m1 = gamma(a, c)", "m2 = gamma(a, a + b)", "m3 = gamma(a, b, a + b)",
    # this kernel prints the value, not the definition, of a distribution
    # command, so no text of `gamma(a, b, c)` is recorded
] + text_forms(["u1", "u2", "m1", "m2"]), [
    {"action": "reject", "line": "k1 = Gamma(a, b)"},
    {"action": "reject", "line": "k3 = gammaRegularized(a)"},
    {"action": "reject", "line": "k4 = gamma(a, b, c, d)"},
    {"action": "set_number", "label": "c", "value": 4},
])

# another case, a wrong number of arguments, and spaces
case("special", ["a = 0.5", "b = 2", "n1 = erf ( a )", "n2 = polygamma( 1 , 2 )", "n3 = beta( 2 , 3 )",
                  "n4 = sinIntegral (1)", "n5 = Dirac( a , b )", "n6 = Heaviside ( 0 )",
                  "n7 = psi( a )", "n8 = gamma( a , b )", "n9 = ibeta( 2 , 3 , 0.5 )"]
     + text_forms([f"n{k}" for k in range(1, 10)]), [
    {"action": "reject", "line": "k1 = Erf(a)"},
    {"action": "reject", "line": "k2 = PSI(a)"},
    {"action": "reject", "line": "k3 = dirac(a)"},
    {"action": "reject", "line": "k4 = heaviside(a)"},
    {"action": "reject", "line": "k5 = Beta(2, 3)"},
    {"action": "reject", "line": "k6 = sinintegral(1)"},
    {"action": "reject", "line": "k7 = CosIntegral(1)"},
    {"action": "reject", "line": "k8 = expintegral(1)"},
    {"action": "reject", "line": "k9 = erf(a, a)"},
    {"action": "reject", "line": "k10 = psi(1, 2)"},
    {"action": "reject", "line": "k11 = beta(2)"},
    {"action": "reject", "line": "k12 = betaRegularized(2, 3)"},
    {"action": "reject", "line": "k13 = ibeta(2, 3, 0.5, 1)"},
    {"action": "reject", "line": "k14 = sinIntegral(1, 2)"},
    {"action": "reject", "line": "k15 = Dirac()"},
    {"action": "reject", "line": "k16 = erf"},
    {"action": "reject", "line": "k17 = erf + 1"},
    {"action": "reject", "line": "k18 = erf((1, 2))"},
    {"action": "reject", "line": "k20 = beta(1, 2, 0.5, 2)"},
    {"action": "reject", "line": "k21 = psi(a, a)"},
    {"action": "reject", "line": "k22 = Heaviside(a, a)"},
])

# the values follow a number they read
case("special", [
    "a = 0.5", "n1 = erf(a)", "n2 = psi(a)", "n3 = sinIntegral(a)", "n4 = cosIntegral(a)",
    "n5 = expIntegral(a)", "n6 = Heaviside(a)", "n7 = Dirac(a)", "n8 = polygamma(1, a)",
    "n9 = beta(a, a)", "n10 = beta(a, a, a)", "n11 = betaRegularized(a, a, a)", "n12 = gamma(a, a)",
    "n13 = gammaRegularized(a, a)", "n14 = ibeta(a, a, a)", "n15 = polygamma(a, a)",
    "u1(x) = erf(x) + psi(a)", "u2(x) = beta(x, a, a) + gamma(x, a)",
] + text_forms([f"n{k}" for k in range(1, 16)] + ["u1", "u2"]), [
    {"action": "set_number", "label": "a", "value": 1.5},
    {"action": "set_number", "label": "a", "value": 0},
    {"action": "set_number", "label": "a", "value": -2.5},
    {"action": "set_number", "label": "a", "value": 3},
])

# the derivatives without the CAS: `NDerivative`, and the tangent and its
# slope. This kernel prints the value, not the definition, of these
# commands, so no text of them is recorded.
case("derivatives", [
    "b = 3", "u1(x) = erf(x)", "d1 = NDerivative(u1)", "t1 = Tangent(0.5, u1)", "s1 = Slope(t1)",
    "e1 = NDerivative(u1, 2)", "u2(x) = psi(x)", "d2 = NDerivative(u2)", "t2 = Tangent(1, u2)",
    "s2 = Slope(t2)", "u3(x) = sinIntegral(x)", "d3 = NDerivative(u3)", "t3 = Tangent(2, u3)",
    "s3 = Slope(t3)", "u4(x) = cosIntegral(x)", "d4 = NDerivative(u4)", "t4 = Tangent(2, u4)",
    "s4 = Slope(t4)", "u5(x) = expIntegral(x)", "d5 = NDerivative(u5)", "t5 = Tangent(1, u5)",
    "s5 = Slope(t5)", "u6(x) = Heaviside(x)", "d6 = NDerivative(u6)",
    "u7(x) = Dirac(x)", "d7 = NDerivative(u7)",
    "u8(x) = polygamma(1, x)", "d8 = NDerivative(u8)",
    "u9(x) = polygamma(0, x)", "d9 = NDerivative(u9)",
    "u10(x) = x!", "d10 = NDerivative(u10)", "l10 = Tangent(2, u10)", "s10 = Slope(l10)",
    "u11(x) = gamma(x)", "d11 = NDerivative(u11)", "l11 = Tangent(2, u11)", "s11 = Slope(l11)",
    "u12(x) = 2 erf(x) + erf(x)^2", "d12 = NDerivative(u12)", "l12 = Tangent(1, u12)",
    "s12 = Slope(l12)",
    "u13(x) = erf(2x) + psi(x^2) + sinIntegral(3x) b", "d13 = NDerivative(u13)",
    "t13 = Tangent(1, u13)", "s13 = Slope(t13)",
    "u14(x) = Heaviside(2x) + Dirac(x - 1)", "d14 = NDerivative(u14)",
    "u15(x) = expIntegral(x^2) + cosIntegral(2x)", "d15 = NDerivative(u15)",
    "u16(x) = polygamma(b, x)", "d16 = NDerivative(u16)",
    "u17(x) = gamma(x, 3)", "d17 = NDerivative(u17)",
    "u18(x) = beta(x, 3)", "d18 = NDerivative(u18)",
    "u19(x) = betaRegularized(x, 3, 0.5)", "d19 = NDerivative(u19)",
    "u20(x) = gammaRegularized(x, 3)", "d20 = NDerivative(u20)",
], [
    {"action": "set_number", "label": "b", "value": 0},
    {"action": "set_number", "label": "b", "value": 1},
    {"action": "set_number", "label": "b", "value": 1.5},
    {"action": "set_number", "label": "b", "value": 2},
])

# A function of one variable, and a line, take the first of the arguments.
case("firstargument", [
    "a = 3", "f(x) = x^2", "A = (0, 1)", "B = (1, 3)", "g = Line(A, B)", "h: y = -x + 2",
    "n1 = f(a, 4)", "n2 = f(a, 4, 5)", "n3 = g(a, 4)", "n4 = h(a, 4, 5)", "n5 = g(a)",
    "u(x) = f(x, 1) + g(x, 2)", "n6 = u(a, 7)",
], [
    {"action": "set_number", "label": "a", "value": -2},
    {"action": "move", "label": "B", "x": 1, "y": -1},
    {"action": "move", "label": "B", "x": 0, "y": 3},
])

cases.write()
