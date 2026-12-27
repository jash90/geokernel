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

cases.write()
