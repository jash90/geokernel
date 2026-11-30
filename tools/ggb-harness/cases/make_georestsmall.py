"""Record point surds, transformations of Cartesian curves and geometry conditionals."""

from caselib import Cases, mv, setn


cases = Cases("georestsmall")


def case(topic, script, steps=(), *, curve=False):
    cases.case(topic, script.splitlines(), list(steps))
    if curve:
        cases.cases[-1]["sample_curves"] = True


# CommandsTest.cmdSurdText tests the point form at (1, 1).
case("surdpoint", """A = (1, 1)
s = SurdText(A)""", [mv("A", 0.5, -0.75), mv("A", 0, 0)])
case("surdpoint", """A = (1, 2)
B = (2, 3)
g = Line(A, B)
P = Intersect(g, xAxis)
s = SurdText(P)
Q = (sqrt(2), -sqrt(3) / 2)
u = SurdText(Q)""", [mv("B", 2, 2), mv("A", 0, 2), mv("B", 2, -2)])

case("dilatecurve", """A = (1, 2)
n = 2
r = 1 / n
c = Curve(t + x(A), t^2 + y(A), t, -2, 3)
d = Dilate(c, r)
q = Dilate(c, r, A)""", [mv("A", -1, 3), setn("n", -2), setn("n", 0), setn("n", 1)], curve=True)
case("dilatecurve", """A = (1, 2)
B = (4, 0)
n = 2
c = Curve(t + x(B), t^2 + y(B), t, 0, n)
d = Dilate(c, n)
q = Dilate(c, n, A)""", [mv("B", 1, 2), setn("n", 0), setn("n", -1), setn("n", 2)], curve=True)

case("matrixcurve", """A = (2, 1)
n = 2
c = Curve(t + x(A), t^2 + y(A), t, -2, 2)
m = {{n, 1}, {0, 1}}
d = ApplyMatrix(m, c)
r = {{1, 0, 2}, {0, 1, 1}, {1, 0, n}}
q = ApplyMatrix(r, d)""", [setn("n", 0), mv("A", 0, -2), setn("n", -1)], curve=True)
case("matrixcurve", """A = (1, 2)
n = 2
c = Curve(t, t^2 + x(A), t, -2, 3)
m = {{1, 0}, Sequence(n)}
d = ApplyMatrix(m, c)""", [setn("n", 3), mv("A", 0, 2), setn("n", 2)], curve=True)

case("matrixfunction", """A = (1, 2)
n = 2
f(x) = x^2 + x(A)
m = {{n, 1}, {1, 0}}
c = ApplyMatrix(m, f)
r = {{1, 1, 0}, {1, 0, 1}, {0, 1, n}}
d = ApplyMatrix(r, f)""", [mv("A", -1, 2), setn("n", -1), setn("n", 0)], curve=True)
case("matrixfunction", """A = (1, 2)
n = 2
f = Function(sin(x) + x(A), -1, 2)
m = {{1, 0}, Sequence(n)}
c = ApplyMatrix(m, f)""", [setn("n", 3), mv("A", 0, 2), setn("n", 2)], curve=True)

case("dilatecurve", """A = (2, 3)
n = 2
c = Curve(t, x(A) * t, t, 0, 1)
d = Dilate(c, n, A)
l = Length(d, 0, 1)""", [mv("A", 0, 0), setn("n", -1)], curve=True)
case("matrixcurve", """A = (2, 3)
n = 2
c = Curve(t, x(A) * t, t, 0, 1)
m = {{1, 0}, {0, n}}
d = ApplyMatrix(m, c)
l = Length(d, 0, 1)""", [mv("A", 1, 0), setn("n", 0)], curve=True)

# CommandsTest.cmdIf covers coordinate branches. These constructions test
# the same selection rules with geometric objects and dependent readers.
case("ifgeometry", """A = (0, 0)
B = (2, 1)
C = (1, 0)
D = (1, 1)
g = Line(A, B)
h = Line(C, D)
b = x(B) > 0
e_{l} = y(B) > 0
l = If(b, g, e_{l}, h, xAxis)
q = If(x(B) > 0, g)
P = Intersect(l, yAxis)""", [mv("B", -2, 1), mv("B", -2, -1), mv("B", 0, 0), mv("B", 2, 0)])
case("ifgeometry", """A = (0, 0)
B = (2, 1)
C = (1, -2)
D = (1, 1)
g = Segment(A, B)
h = Segment(C, D)
b = x(B) > 0
l = If(b, g, h)
M = Midpoint(l)
r = Ray(A, B)
s = Ray(C, D)
u = If(b, r, s)""", [mv("B", -2, 1), mv("D", 1, -2), mv("B", 2, 0)])
case("ifgeometry", """A = (0, 0)
B = (2, 1)
C = (1, -2)
r = 1 / x(B)
k = Circle(A, r)
m = Circle(C, 2)
b = y(B) > 0
q = If(b, k, m)
d = Radius(q)""", [mv("B", 0, 1), mv("B", 1, -1), mv("C", 2, 3), mv("B", 1, 1)])
case("ifgeometry", """A = (0, 0)
B = (2, 1)
r = x(A)
k: 2x^2 + 3y^2 = 7
m: 3x^2 + 2y^2 + r x = 7
b = y(B) > 0
q = If(b, k, m)
d = FirstAxisLength(q)""", [mv("B", 2, -1), mv("A", 1, 2), mv("B", 2, 1)])

case("matrixfunction", """f(x) = x^2
m = {{0, 1}, {1, 0}}
c = ApplyMatrix(m, f)""", curve=True)
cases.cases[-1]["view"] = [3, 3, -2, 4, 50, 50]

case("matrixfunction", """f(x) = x^2
a = -2
b = 3
g = Function(f, a, b)
m = {{0, 1}, {1, 0}}
c = ApplyMatrix(m, g)""", [setn("b", 4), setn("a", 5), setn("a", 1)], curve=True)
cases.cases[-1]["file_loading"] = True

reference = Cases("georestsmall")
reference.case("iflimited", """A = (0, 0)
B = (4, 0)
C = (0, 3)
r = Segment(A, B)
b = x(B) > 0
s = If(b, r, Segment(A, C))""".splitlines(), [])

# The text of a complex number: a free point in the style COORD_COMPLEX.
cases.case("surdcomplex", ["A = 1 + 2i", "s = SurdText(A)"], [])

# A zero matrix entry drops its term from the image expression of a curve
# (GeoCurveCartesian.matrixTransform with ExpressionNode.multiply and plus):
# the identity keeps the signed zero of -t at t = 0, and the projective row
# (0, 0, 1) keeps the image finite where the second coordinate is NaN.
case("matrixcurve", """c = Curve(-t, -t, t, -1, 1)
d = ApplyMatrix({{1, 0}, {0, 1}}, c)""", curve=True)
case("matrixcurve", """n = 1
c = Curve(t, sqrt(t), t, -1, 1)
r = {{1, 0, 0}, {0, n, 0}, {0, 0, 1}}
d = ApplyMatrix(r, c)""", [setn("n", 0), setn("n", 2)], curve=True)

# A curve image keeps a constant zero coordinate as the constant +0, which a
# later projective row multiplies into a +0 denominator: both coordinates go
# to positive infinity. Curve(0, t, ...) starts from a literal zero.
case("matrixcurve", """c = Curve(t, t, t, -1, 1)
d = ApplyMatrix({{0, 0}, {0, 1}}, c)
e = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {-1, 0, 0}}, d)
k = Curve(0, t, t, -1, 1)
q = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {-1, 0, 0}}, k)""", curve=True)


def redefine(line):
    return {"action": "redefine", "line": line}


def wide_view():
    # the view range of a function graph becomes the parameter range of
    # its image curve: [-10, 10] here
    cases.cases[-1]["view"] = [3, 3, -2, 4, 50, 50]


# matrixTransform multiplies each coordinate by its matrix entry and adds a
# constant third column. The entry 0 (either sign) replaces a product by the
# constant itself, a zero addend is left out, and a zero factor of 1 keeps
# the coordinate: none of them lets the NaN of sqrt(t) for t < 0 through.
case("matrixcurve", """c = Curve(t, sqrt(t), t, -1, 1)
s = ApplyMatrix({{-0, 1}, {1, -1}}, c)
o = ApplyMatrix({{-0, -0}, {0, 1}}, c)""", curve=True)

# The same rules read the entries as they are now: an entry that passes
# through 0 or 1 and leaves again simplifies only while it is there.
case("matrixcurve", """n = 2
c = Curve(t, sqrt(t), t, -1, 1)
d = ApplyMatrix({{n - 2, 1}, {1, n - 1}}, c)""",
     [setn("n", 3), setn("n", 1), setn("n", 2)], curve=True)

# An undefined entry reads as NaN and an infinite one as that infinity.
case("matrixcurve", """n = 1
u = 0 / n
p = 1 / n
c = Curve(t, sqrt(t), t, -1, 1)
d = ApplyMatrix({{1, u}, {0, 1}}, c)
e = ApplyMatrix({{1, p}, {0, 1}}, c)""", [setn("n", 0), setn("n", -2)], curve=True)

# The third column is an addend and the third row a divisor, built with the
# same operations. A literal -0 entry keeps its sign in a divisor.
case("matrixcurve", """n = 1
c = Curve(t, sqrt(t), t, -1, 1)
d = ApplyMatrix({{1, 0, 0}, {0, 1, 0}, {n, 0, 1}}, c)
e = ApplyMatrix({{1, 0, n}, {0, 1, 0}, {0, 0, 1}}, c)
k = Curve(t, t, t, -1, 1)
r = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {-0, 0, 0}}, k)""",
     [setn("n", 0), setn("n", -1)], curve=True)

# The length and the derivative of an image read the derivatives of its
# coordinates; a zero third row divides by the constant +0.
case("matrixcurve", """n = 2
c = Curve(t, t^2, t, 0, 1)
d = ApplyMatrix({{1, 0}, {0, n}}, c)
l = Length(d, 0, 1)
g = Derivative(d)
e = ApplyMatrix({{1, 0, 0}, {0, 1, 0}, {0, 0, 0}}, c)
m = Length(e, 0, 1)""", [setn("n", 0), setn("n", -1)], curve=True)

# A point takes the image at its parameter; an intersection solves the
# pulled-back line. The projective image of matrixcurve-005 stays defined
# at t < 0 while n = 0.
case("matrixcurve", """n = 1
c = Curve(t, t^2, t, -2, 2)
d = ApplyMatrix({{0, 1}, {1, 0}}, c)
P = Point(d, 0.5)
Q = Intersect(d, xAxis)
e = Curve(t, sqrt(t), t, -1, 1)
f = ApplyMatrix({{1, 0, 0}, {0, n, 0}, {0, 0, 1}}, e)
R = Point(f, -0.5)
S = Point(f, 0.25)""", [setn("n", 0), setn("n", 1)], curve=True)

# Redefining the matrix rebuilds the image expressions from the new
# entries: a 2 by 2 one, then a 3 by 3 one that still reads the slider.
case("matrixcurve", """n = 1
c = Curve(t, sqrt(t), t, -1, 1)
m = {{1, 0}, {0, n}}
d = ApplyMatrix(m, c)""", [
    redefine("m = {{1, 0}, {0, 0}}"),
    redefine("m = {{0, 0, 1}, {0, n, 0}, {-1, 0, 1}}"),
    setn("n", 0),
    setn("n", -1),
], curve=True)

# Every image starts from the simplified expressions of the one before: the
# constant +0 of the first image survives the later products as long as no
# divisor is involved, even under an undefined entry.
case("matrixcurve", """c = Curve(t, sqrt(t), t, -1, 1)
d = ApplyMatrix({{0, 0}, {0, 1}}, c)
e = ApplyMatrix({{-1, 0}, {1, 1}}, d)
f = ApplyMatrix({{0, 1}, {1, 0}}, e)
g = ApplyMatrix({{1, 1}, {0, 1}}, f)
h = ApplyMatrix({{1, 0}, {0, 1}}, g)
n = 1
u = 0 / n
k = ApplyMatrix({{1, u}, {0, 1}}, f)
p = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {-1, 0, 0}}, g)""", [setn("n", 0)], curve=True)

# A dilated curve is a product with its ratio, so a zero entry drops it
# but a nonzero one keeps the signed zero of the product.
case("matrixcurve", """c = Curve(t, sqrt(t), t, -1, 1)
d = Dilate(c, 0)
e = ApplyMatrix({{-1, 0}, {0, 0}}, d)""", curve=True)

# A function graph becomes a curve with the view as its parameter range
# before the same expressions are built; its values are NaN for x < 1.
case("matrixfunction", """A = (1, 2)
n = 2
f(x) = sqrt(x - x(A))
c = ApplyMatrix({{1, 0}, {n, 1}}, f)""", [setn("n", 0), mv("A", 0, -2), setn("n", 1)], curve=True)
wide_view()

# A restricted domain is an If condition in the second coordinate; the
# image keeps x finite where the function is undefined.
case("matrixfunction", """n = 2
f = Function(sin(x), -1, 2)
c = ApplyMatrix({{1, 0}, {n, 1}}, f)
P = Point(c, 0)
Q = Point(c, -5)""", [setn("n", 0), setn("n", -1)], curve=True)
wide_view()

# A graph whose expression is a literal number, under a divisor that reads
# only that coordinate.
case("matrixfunction", """f(x) = 0
g(x) = 1
p = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {0, -1, 0}}, f)
q = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {0, -1, 0}}, g)
r = ApplyMatrix({{-1, 0}, {0, 1}}, f)""", curve=True)
wide_view()

# transformList gives a curve and a function leaf the image expressions of
# the direct form.
cases.case("matrixlist", """n = 2
c = Curve(t, sqrt(t), t, -1, 1)
f(x) = x^2
l = {c, f}
w = ApplyMatrix({{1, 0}, {0, n}}, l)
v = ApplyMatrix({{0, 1}, {1, n}}, {f, c})""".splitlines(),
           [setn("n", 0), setn("n", -1)])
wide_view()

# A numerator that does not read the parameter over a divisor that does: the
# zero first product of the quotient rule gives way to the negated second one.
case("matrixcurve", """n = 2
c = Curve(t, t^2, t, 1, 2)
d = ApplyMatrix({{0, 0, 1}, {0, 0, 1}, {1, 0, 0}}, c)
a = Length(d, 1, 2)
e = ApplyMatrix({{0, 0, 2}, {0, 0, n}, {1, 0, 1}}, c)
b = Length(e, 1, 2)
f = ApplyMatrix({{1, 0, 0}, {0, 0, n}, {0, 1, 1}}, c)
g = Length(f, 1, 2)
k = Derivative(f)""", [setn("n", 0), setn("n", -1)], curve=True)

cases.write()
reference.write("reference")
