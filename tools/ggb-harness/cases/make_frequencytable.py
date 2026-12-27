"""FrequencyTable output for data, classes and live charts."""

from caselib import Cases, setn

cases = Cases("frequencytable")
reload = dict(action="reload_ggb")
history = [dict(action="undo"), dict(action="redo"), reload]
values = ["n = 2", "l = {3, n, 2, 1, n, 6, 8, 3}", "k = {0, 2, 4, 8}",
          "b = n > 1", "s = n / 16"]
edits = [setn("n", 1), reload, setn("n", 4), *history]
for arguments in [
    "l", "false, l", "true, l", "b, l", "l, 1", "l, 1 / 8", "l, s",
    "true, l, 1", "false, l, 1 / Length(l)", "b, l, s", "k, l", "b, k, l",
    "true, k, l", "false, k, l", "k, l, true", "k, l, false", "k, l, b",
    "b, k, l, true", "false, k, l, b", "k, l, b, 2", "k, l, true, s",
    "b, k, l, b, s", "true, k, l, false, 3", "false, k, l, true, 2",
    "{1, 2, n, 3}", "{0, 2, 4, 8}, l", "k, {0, 1, n, 3, 4, 8}",
    "Reverse(k), l", "k, Sort(l)", "Sequence(j^2, j, 1, n)",
]:
    cases.case("data", values + [f"freq = FrequencyTable({arguments})"], edits)

for expr in ["{1, 1, 2, 2, 2, n}", "{n, 2.33333, -0.5, 1 / 3, 0, 1 / 3}",
             "{0.1 + 0.2, 0.3, 0.30000000001, 0.300000001, n}",
             '{"a", "C", "a", "b", "A"}', '{"one word", "a_b", "a_b", "x+1"}',
             '{"", " ", "s", "s"}']:
    for args in ["l", "true, l", "l, 1 / Length(l)", "true, l, 2"]:
        cases.case("labels", ["n = 2", "l = " + expr, f"v = FrequencyTable({args})"],
                   [setn("n", 3), reload])

for chart in [
    "BarChart({1, 2, 4}, {1, n, 3})", "BarChart({1, 2, 4}, {1, n, 3}, 0.5)",
    "BarChart(0, 6, {1, n, 3})", "BarChart(l, 0.75)",
    "Histogram(k, l)", "Histogram(k, l, true)", "Histogram(k, l, false)",
    "Histogram(k, l, true, s)", "Histogram(true, k, l, true, 2)",
    "HistogramRight(k, l, true)", "Histogram(k, {2, n, 5})",
]:
    cases.case("chart", values + ["h = " + chart, "v = FrequencyTable(h)"], edits)

edge_edits = [setn("n", 0), reload, setn("n", -1), setn("n", 3), *history]
for arguments in [
    # Data outside the classes
    "{2, 4}, {-1, 0, n, 3, 9}",
    "true, {2, 4}, {-1, 0, n, 3, 9}",
    "{10, 20}, {1, n, 3}",
    "{0, 2, 4}, {n, n, n}",
    "{-1.5, -0.5, 1 / 3, 2}, {-1, -0.5, 0, 1 / 3, n}",
    # Lists that become too short, then recover
    "Sequence(j, j, 0, n), {0, 1, 2, 3}",
    "Sequence(j, j, 1, n)",
    # Scale values and header selection
    "Sequence(j, j, 1, n), 1 / 3",
    "{n}, 1",
    "{1, n, 3}, n - 2",
    "{1, 2, 2}, sqrt(n)",
    # Density zero, negative, then positive
    "{0, 2, 4}, {1, n, 3}, true, n",
    "{0, 2, 4}, {1, n, 3}, false, n",
    # Numeric and scaled text labels
    "{0.001, 0.002, 0.004, n}",
    "{1000000000, 0.5, -1000000000, n}",
    'true, {"b", "a", "b"}, n / 3',
]:
    cases.case("edge", ["n = 2", f"freq = FrequencyTable({arguments})"],
               edge_edits)

for expr in [
    '{"10", "9", "2", "-1", "10"}',
    '{"a&b", "50%", "#1", "a&b"}',
    '{" a", "a", "a ", "a"}',
    '{"😀", "～", "ą", "z"}',
]:
    cases.case("edgelabels", [f"l = {expr}", "v = FrequencyTable(l)"],
               [reload])

for chart in [
    'BarChart({"A", "B"}, {n, 1})', 'BarChart({"Hello", "B", "A"}, {n, 1, 2}, 0.4)',
    'BarChart({-0.1, 0.2, 0.3}, {1, n, 3}, 0.1)', 'BarChart({1/3, 5/3}, {1, n})',
    'BarChart(2, 7, {1, n, 3})', 'BarChart({1, 1, 2, n}, 1, 0.5)',
    'Histogram(k, l, b)', 'Histogram(true, k, l, false)',
    'HistogramRight(k, l, false)', 'Histogram({0, 1, 2}, {n, 4})',
]:
    cases.case("chartlabels", values + ["h = " + chart, "v = FrequencyTable(h)"], edits)

for expr in [
    '{"50%", "25%", "25%"}', '{"x_2", "x^2", "π", "α", "λ", "∞"}',
    '{0.333333, 2/3, π, 0.000001, 345.125}',
    '{"x", "x", "x", "x", "y"}', '{1, 2, 2, 3, n}', '{n, n, 2 n, 2 n}',
]:
    for args in ["l", "b, l", "l, s", "true, l, s"]:
        cases.case("readers", ["n = 2", "l = " + expr, "b = n > 1", "s = n / 8",
                   f"v = FrequencyTable({args})", "t = Text(v)", "m = Length(v)"],
                   [setn("n", 1), reload, setn("n", 4), *history])

for chart in ["Histogram(k, l)", "HistogramRight(k, l, true)", "Histogram(b, k, l, b, 2)",
              "BarChart({1, 2, 4}, {1, n, 3})", "BarChart(l, 0.5)",
              'BarChart({"z", "a", "a"}, 0.5)', 'BarChart({"z", "a", "b"}, {2, n, 4})',
              "BarChart(2, 9, {1, n, 3})"]:
    cases.case("nestedchart", values + [f"v = FrequencyTable({chart})"], edits)

for x in ["{1, 2, 4}", '{"a", "b", "c"}', '{"one word", "a label", "a label"}',
          '{"A", "B", "A", "a"}', '{"😀", "～", "ą", "z"}']:
    cases.case("rawbars", ["n = 2", "l = " + x, "h = BarChart(l, n / 2)", "v = FrequencyTable(h)"], edits)

for data in ['{"50%", "25%", "25%"}', "{π, 2/3, 5}", "{10^18, 12, 12, 0}"]:
    for reader in ["v = FrequencyTable(l)", "v = FrequencyTable(n > 0, l)",
                   "v = FrequencyTable(l, n/4)", "v = FrequencyTable(BarChart(l, 1))"]:
        cases.case("template", ["n = 2", "l = " + data, reader,
                   "t = Text(v)", "m = Length(v)", "p = m + 1"],
                   [setn("n", 1), dict(action="undo"), dict(action="redo"), reload,
                    setn("n", 4), *history, reload])
    for reader in ["Length(FrequencyTable(l))", "Length(FrequencyTable(l, n/8))",
                   "Text(FrequencyTable(l))", "Text(FrequencyTable(l, n/8))"]:
        cases.case("anonymous", ["n = 2", "l = " + data, "v = " + reader], edits)

for label in ['"A"', '"α"', '"one word"', '"25%"']:
    cases.case("dynamicbars", ["n = 2", 's = If(n > 1, ' + label + ', "B")',
               'l = {s, "X", "Y"}', "h = BarChart(l, {1, 2, 3})", "v = FrequencyTable(h)"], edits)
for expr in ["Histogram({0, 1, 2}, {0, 0, 1}, n > 1)",
             "HistogramRight({0, 1, 2}, {0, 0, 1}, n > 1)"]:
    cases.case("dynamicbars", ["n = 2", "h = " + expr, "v = FrequencyTable(h)"], edits)

# Class boundaries keep their own value templates. The header of a
# density table is independent of the scale used to count its rows.
gap_edits = [setn("n", 1), reload, setn("n", 3), *history]
for classes in ["{0°, 45°, 90°}", "{0°, n * 30°, 180°}", "{0, π, 2π}",
                "{-π, 0, π}", "{0, 1 / 3, 10^18}"]:
    cases.case("boundaries", ["n = 2", "k = " + classes, "l = {0.1, 0.5, 1}",
               "v = FrequencyTable(k, l)", "m = Length(v)"], gap_edits)
for prefix in ["", "true, "]:
    cases.case("headings", ["n = 2", "k = {0, 2, 4}", "l = {1, n, 3, 3}",
               f"v = FrequencyTable({prefix}k, l, true, 1 / Length(l))"], gap_edits)
for data, scale in [("{n}", "1"), ("{n}", "1.000000001"),
                    ("{1, n, 2}", "0.333333333"), ("{1, n, 2}", "0.3333")]:
    cases.case("headings", ["n = 2", "l = " + data,
               f"v = FrequencyTable(l, {scale})"], gap_edits)
for classes in ["{4, 2, 0}", "{0, n, n, 4}", "{0, 3, n, 4}"]:
    base = ["n = 2", "k = " + classes, "l = {1, 2, 2, 3}"]
    cases.case("boundaries", base + ["v = FrequencyTable(k, l)"], gap_edits)
    cases.case("boundaries", base + ["h = Histogram(k, l)", "v = FrequencyTable(h)"],
               gap_edits)

for data, new in [('{"50%"}', '{"25%", "25%"}'), ("{1, 2}", "{π, 2}"),
                  ("{π, 2}", "{10^18, 12, 12, 0}"), ('{"s"}', '{"s", "50%"}')]:
    for table in [["v = FrequencyTable(l)", "m = Length(v)"],
                  ["m = Length(FrequencyTable(l))"]]:
        cases.case("editlist", ["l = " + data, *table, "q = m + 1", "b = m > 78"],
                   [dict(action="redefine", line="l = " + new),
                    dict(action="add", line="a = 1"), *history,
                    dict(action="redefine", line="l = " + data), *history])
        cases.cases[-1]["track_live_labels"] = True

# The table reads the histogram algorithm's arrays even if area is
# undefined, and the algorithm can reuse them when the class list shrinks.
for hist in ["Histogram", "HistogramRight"]:
    for opts in ["k, l", "k, l, false", "true, k, l, true, 2"]:
        for classes, data in [("{0, 2, 4}", "{1, 2, n, 5}"),
                              ("{0, n, 4}", "{1, 2, 2, 3}"),
                              ("{0, 1, n}", "{n, 1, 0, 2}")]:
            cases.case("partialchart", ["n = 2", "k = " + classes, "l = " + data,
                       f"h = {hist}({opts})", "v = FrequencyTable(h)", "m = Length(v)"],
                       [setn("n", 4), reload, setn("n", 1), *history])
    for opts in ["k, l", "k, l, false", "true, k, l, true, 2"]:
        cases.case("resize", ["n = 3", "k = Sequence(j, j, 0, n)",
                   "l = {0, 1, 1, 1, 0}", f"h = {hist}({opts})",
                   "v = FrequencyTable(h)", "m = Length(v)"],
                   [setn("n", 2), setn("n", 1), reload, setn("n", 4),
                    setn("n", 2), *history])

for data in ["{0°, 45°, 90°}", "{0, 45°, 90°}", "{n, 90°}", "{n°, 3, 5}",
             "{n°, 2°, 1°}"]:
    for args in ["k", "k, {0.1, 1.1}", "{0, 1, 5}, k"]:
        cases.case("angles", ["n = 2", "k = " + data,
                   f"v = FrequencyTable({args})", f"f = Frequency({args})"], edits)

for chart in ["StickGraph", "StepGraph"]:
    for data in ["{1, 2, n}, {1, 2, 3}", "{(1, n), (2, 2), (π, 3)}",
                 '{"α", "25%", "b"}, {1, n, 3}', "{π, -1, 3}, {n, -2, 0}"]:
        for options in ["", ", true", ", false"]:
            cases.case("graph", ["n = 2", f"h = {chart}({data}{options})",
                       "v = FrequencyTable(h)", "m = Length(v)"], edits)
    for data in ["{(1, n), (2, 2)}", "{1, n, 3}, {2, n, 1}"]:
        cases.case("graph", ["n = 2", f"v = FrequencyTable({chart}({data}))"], edits)
for expr in ["BarChart({1, n, 2}, 0)", "BarChart({1, 3, 5}, {2, n, 3}, 0)",
             "BarChart(0, 0, {1, 2, n})", "BarChart(3, 0, {1, 2, n})",
             'BarChart({"a", "a", "b"}, 0)']:
    cases.case("thinbars", ["n = 2", "h = " + expr, "v = FrequencyTable(h)"], edits)
for val in ["42", "n", "3.5", "{}", "{true, false}"]:
    cases.case("nonchart", ["n = 2", f"v = FrequencyTable({val})"], edits)

# A bar's stored label and a table's numeric formatter are distinct.
for chart in ["BarChart({30°, 60°}, {1.23456, n})",
              "BarChart({0°, n * 30°}, {1.23456, 2})",
              "BarChart({1.23456, 2.34567}, {n, 2})",
              "BarChart({30°, 60°, n°}, 1)",
              "BarChart({30°, 60°}, {1.23456, n}, 1)",
              "BarChart({1, 2}, {30°, n * 30°})",
              "BarChart({π, 10^18}, {1, n})",
              "StepGraph({30°, 60°}, {1.23456, n})",
              "StickGraph({0°, n * 30°}, {1.23456, 2})",
              "Histogram(true, {0, 1, 3}, {0.5, 1.5, 2, 2.5}, n > 1, 2)",
              "Histogram({0, 1, 3}, {2, n})"]:
    cases.case("barangles", ["n = 2", "h = " + chart, "v = FrequencyTable(h)",
               "m = Length(v)"], edits)
    cases.case("barangles", ["n = 2", f"v = FrequencyTable({chart})"], edits)

for expr in ['{1, "a", n, "50%"}', '{"a", n, "50%"}',
             'true, {0, 1, 3}, {0.5, 1.5, n}, true, 2']:
    cases.case("mixedtypes", ["n = 2", f"v = FrequencyTable({expr})"], edits)

cases.write()
