"""Random commands whose values do not depend on the numbers drawn: bounds
that leave one number, lengths of random lists, one-element lists, certain
discrete values and undefined inputs. The values drawn themselves are
checked by unit tests (ranges and when a number is drawn again), as are
`random()` and commands in lower case, which the harness reads as plain
expressions.
"""

from caselib import Cases, setn

cases = Cases("randomcommands")

# == numbers

# `RandomBetween` snaps its bounds to integers and swaps them; equal bounds
# leave one number.
cases.case("between", [
    "n = 3",
    "a = RandomBetween(3, 3)",
    "b = RandomBetween(4.7, 3.2)",
    "c = RandomBetween(n, n)",
    "d = RandomBetween(2, 2, true)",
    "e = RandomBetween(2, 2, false)",
    "g = RandomBetween(1, 0/0)",
    "h = RandomBetween(1, 6) <= 6",
    "k = RandomBetween(1, 6) >= 1",
], [setn("n", 7), setn("n", -2)])

# `RandomUniform(a, a)` is `a`; `Random()` is a number in [0, 1).
cases.case("uniform", [
    "n = 2",
    "a = RandomUniform(n, n)",
    "b = RandomUniform(1, 0/0)",
    "e = RandomUniform(0, 1) < 1",
    "r = Random() < 1",
], [setn("n", 5), setn("n", -1)])

# == lists

# The length of a random list, and a list whose bounds leave one number.
cases.case("lists", [
    "n = 4",
    "a = Length(RandomBetween(1, 6, n))",
    "b = Length(RandomUniform(0, 1, 3))",
    "l = RandomBetween(2, 2, n)",
    "m = RandomUniform(5, 5, 2)",
    "c = RandomBetween(1, 6, 0)",
    "d = Max(RandomBetween(1, 6, 5)) <= 6",
    "s = Sequence(RandomBetween(k, k), k, 1, 4)",
    "t = Length(Unique(Sequence(RandomBetween(k, k), k, 1, n)))",
], [setn("n", 6), setn("n", 2)])

# == elements

cases.case("elements", [
    "n = 3",
    "e = RandomElement({-4})",
    "P = RandomElement({(1, 2)})",
    "f = RandomElement({n})",
    "g = RandomDiscrete({1, 2, 3}, {0, 0, 1})",
    "h = RandomDiscrete({1, 2, 3}, {})",
    "k = RandomDiscrete({1, 2, 3}, {4, 5, -9})",
    "m = RandomDiscrete({n, 2}, {1, 0})",
], [setn("n", 8), setn("n", -1)])

cases.write()
