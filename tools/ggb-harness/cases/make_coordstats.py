"""Coordinates of point lists under CmdMeanX/Y and CmdOneOrTwoListsFunction."""

from caselib import Cases, mv, setn

cases = Cases("coordstats")
commands = ["MeanX", "MeanY", "SDX", "SDY", "SampleSDX", "SampleSDY"]
points = ["n = 2", "A = (1, 2)", "B = (2, n)", "C = (5, 7)", "S = {A, B, C}"]
reload = {"action": "reload_ggb"}
steps = [setn("n", 1), mv("A", -1, 3), {"action": "undo"}, {"action": "redo"},
         reload, setn("n", 3), mv("C", 4, 5), reload]

for cmd in commands:
    for source in ["S", "{A,B,C}", "Reverse(S)", "First(S,n)",
                   "Take(S,1,n)", "If(n>1,S,{A,C})", "Sort(S)"]:
        cases.case("lists", points + [f"q = {cmd}({source})", "r = 2 q + n"], steps)

    # SD and SampleSD take at least two separate points too. The means
    # override that dispatcher and insist on one list.
    if cmd not in ("MeanX", "MeanY"):
        for source in ["A,B", "A,B,C", "(n,1),(3,n)", "C,A,C,B"]:
            cases.case("separate", points + [f"q = {cmd}({source})"], steps)

    for source in ["{A}", "{}", "{A,B,n}", "{1,n,5}", "{v, v}", "{v,A}",
                   "{(n,2),(n,5)}", "{(2,n),(4,n)}", "{(n,1),(n,1),(n,1)}"]:
        cases.case("edges", points + ["v = (2, 1)", f"q = {cmd}({source})"],
                   [setn("n", 1), reload, setn("n", 3), reload])

    for source in ["{2+ί, n + 3ί}", "{(2, n), (4, 1), (6, -2)}",
                   "Sequence((k,k^2+n), k, 1, n+1)", "Zip((k, k^2), k, {1,n,3})"]:
        cases.case("computed", ["n = 2", f"S = {source}", f"q = {cmd}(S)"],
                   [setn("n", 3), reload, setn("n", 1), reload])

    for source in ["{(100000000,n), (100000001,n), (100000002,n)}",
                   "{(n, 100000000), (n, 100000001), (n, 100000002)}",
                   "{(-n,1/3), (2n,0.2), (n/3,1/7)}"]:
        cases.case("precision", ["n = 2", f"q = {cmd}({source})"],
                   [setn("n", 3), reload, setn("n", -2), reload])

    # For SDX/Y and SampleSDX/Y two lists enter the inherited two-list
    # handler, which throws in this Desktop revision. They create no
    # result. Cover the clean refusal directly in paired.rs, since the
    # reference harness cannot record a Java exception as a reject step.
    rejected = ["A", "A, 2", "1, 2, 3", "v, B", "v, A, B", "S, 2"]
    if cmd in ("MeanX", "MeanY"):
        rejected.extend(["A,B", "A,B,C", "S,S"])
    cases.case("reject", points + ["v = (2, 1)"],
               [{"action": "reject", "line": f"q = {cmd}({s})"} for s in rejected])

# The two coordinates of a complex point still participate. Include
# the other moment commands which share this list reader.
for cmd in commands + ["Covariance", "SYY", "SigmaYY", "SXY", "SigmaXY",
                       "PMCC", "Spearman", "SXX", "SigmaXX"]:
    for source in ["{2+ί, n + 3ί, 6-ί}", "{2+ί, B, C}", "{2+ί, n}"]:
        cases.case("complex", points + [f"q = {cmd}({source})"], steps)
    if cmd not in ("MeanX", "MeanY"):
        for source in ["2+ί, n + 3ί, 6-ί", "2+ί, B, C", "B, C, 2+ί"]:
            cases.case("complexargs", points + [f"q = {cmd}({source})"], steps)

# If a point has a missing coordinate, check both moments, including
# the one on the other axis. Distinguish infinities from undefined points.
for cmd in commands:
    for source in ["(1,sqrt(-1))", "(sqrt(-1),1)", "(1,0/0)", "(0/0,1)",
                   "(1,1/0)", "(1/0,1)", "(1,sqrt(n-3))", "(sqrt(n-3),1)",
                   "(1,1/(n-2))", "(1/(n-2),1)"]:
        cases.case("partial", ["n = 2", f"q = {cmd}({{{source}, (3,3)}})"],
                   [setn("n", 4), reload, setn("n", 2), reload])
    cases.case("partial", ["n = 2", "P = (1,sqrt(n-3))", "Q = (sqrt(n-3),1)",
                           f"q = {cmd}({{P,Q}})"],
               [setn("n", 4), reload, setn("n", 1), reload])

    if cmd not in ("MeanX", "MeanY"):
        operands = points + ["v = (2,1)"]
        for source in ["n + n*ί, A+v", "v+A, n+ί", "v-A,A", "(A-B),A", "(A-B)+C,A"]:
            cases.case("vectorargs", operands + [f"q = {cmd}({source})"], steps)
        cases.case("vectorargs", operands, [
            {"action": "reject", "line": f"q = {cmd}({s})"}
            for s in ["2v,A", "A,v+v", "n+ί,2v"]])

# Anonymous command arguments have no label to force a point or a
# vector. A literal pair on the left and on the right can give different
# kinds. Exercise both the construction and the XML reader.
points_and_vector = points + ["v = (2,1)"]
for arg in ["v-A", "A-v", "v+A", "A+v", "(2,1)-v", "(2,1)+v", "2v-A",
            "A-2v", "2*v+A", "A+2*v", "v-2*A", "2*A", "(n,2)*2", "-A",
            "n*A", "(A-B)-v", "A-(B-v)", "v-(A-B)", "v+2+ί", "(n+ί)+v",
            "Element(S,n)-v", "v-Element(S,n)", "If(n>1,A,v)", "Vector(A)-A",
            "A-Vector(A)", "A+(A-v)", "v+(A-v)", "v+(v-A)", "v-(v+A)"]:
    cases.case("operands", points_and_vector + [f"q = SDX({arg}, B)"], steps)
for arg in ["v-(2,1)", "v+(2,1)", "v-v", "v+v", "v+v-v", "2v-(3,n)", "2*v+3*v",
            "2*(2,1)", "2 * (n,1)", "-v", "-(2,1)", "-n*v", "n*v", "v/n",
            "v*n", "If(n==2,v,A)", "v-(v+(2,1))", "v+(v+(2,1))", "v*C",
            "v+0", "0+v", "2/3*(1,n)", "(3/2)*(n,2)", "v+(n,n^2)", "v-(n,n^2)",
            "(v+v)-(n,2)", "v-(n^2,1)+(n,2)"]:
    cases.case("vectors", points_and_vector, [
        {"action": "reject", "line": f"q = SDX({arg}, B)"},
        {"action": "reject", "line": f"q = SampleSDY(B, {arg})"}])

# A numeric subexpression can still contain a point. Both operand
# orders matter when GeoGebra chooses the class of an anonymous pair.
factors = points_and_vector + ["f(x) = x^2"]
for factor in ["x(A)", "y(A)", "x((2,1))", "x((n,1))", "x(A-B)", "x(v-A)",
               "x(A+v)", "x(Element(S,n))", "abs(x(A))", "sin(x(A))",
               "2+x(A)", "x(A)+2", "n+x(A)", "x(A)^2", "2^x(A)",
               "f(x(A))", "f(n)", "f(2)", "-x(A)", "x(A)-x(B)", "A*B",
               "x(A)*0+1"]:
    for arg in [f"({factor})*(1,2)", f"v*({factor})"]:
        cases.case("factors", factors + [f"q = SDX({arg}, B)",
                                        f"r = Covariance({arg}, B)"], steps)
for factor in ["x(v)", "x(v+v)", "x(v+(1,2))", "Length(v)", "Length(A)",
               "Distance(A,B)", "If(n>1,x(A),n)", "If(n>1,2,1)",
               "If(n>1,n,x(A))", "n+2", "sin(n)", "n", "2", "-x(v)", "-2", "v*v"]:
    cases.case("vfactors", factors, [
        {"action": "reject", "line": f"q = SDX(({factor})*(1,2), B)"},
        {"action": "reject", "line": f"q = Covariance(v*({factor}), B)"}])

# Lists also accept vectors, but return undefined for these statistics
# when the first row is a vector. Check the copied class after a reload.
for arg in ["v*x(A)", "x(A)*v", "v*x(v)", "v*f(2)", "f(2)*v", "x(A)*(1,2)",
            "2*(1,2)", "(1,2)*2", "v+2", "v-(2,1)", "v-v", "v+(1,2)",
            "(2,1)+v", "v*(2+3)", "v/(x(A)+1)", "x(A)*v+v", "v*n", "v", "A",
            "v-A", "A-v", "v+v", "If(n==2,v,A)", "x(A)*(n,1)", "x(A)*v+(n,2)"]:
    cases.case("rowfactors", factors + [f"L = {{{arg}, B}}",
                                         "q = SDX(L)",
                                         f"r = Covariance({{{arg}, B}})"], steps)

cases.write()
