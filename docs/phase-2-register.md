# Phase 2 register

Steps follow section 7 of the focused desktop-parity plan.
Sound follows section 3.3 item 3.
A marker records a gap whose remaining work depends on a deferred feature.
Recorded mismatches still take part in golden and t-pairs replay.
Markdown reasons and matrix notes use the numbered step or sound prefix.
Replay ledgers use `phase = 2` and a string `phase_step`.

Counts are per ledger. The differences tables count Markdown rows, including one row
per family. For the prose tables, the open count uses unmarked rows without
`Forced:`. Matrices count open status rows and explicitly deferred rows.
The TOML counts include every recorded mismatch. Giac overlays count their own
mismatches and omit agreement entries.

Regenerate this file with `python3 -I tools/check_gap_documentation.py --write-register`.

| Ledger | Phase 1 open | Phase 2 deferred |
| --- | ---: | ---: |
| DIFFERENCES.md (prose) | 77 | 78 |
| DIFFERENCES.md (Golden corpus gap families) | 12 | 27 |
| DIFFERENCES.md (Verified t-pairs gap families) | 4 | 157 |
| docs/command-matrix.csv | 0 | 101 |
| docs/script-commands.csv | 0 | 27 |
| docs/mode-matrix.csv | 0 | 67 |
| docs/options-matrix.csv | 0 | 15 |
| docs/property-matrix.csv | 4 | 11 |
| docs/animation-matrix.csv | 0 | 0 |
| docs/kinds.csv | 7 | 0 |
| crates/geo-golden/known-gaps.toml | 12 | 535 |
| crates/geo-golden/t-pairs-gaps.toml | 4 | 256 |
| DIFFERENCES.md (Import gap families) | 0 | 0 |
| crates/geo-import/known-import-gaps.toml | 0 | 0 |
| crates/geo-golden/known-gaps-giac.toml | 0 | 1 |
| crates/geo-golden/t-pairs-gaps-giac.toml | 0 | 3 |

## Step 1. Further probability

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2294](../DIFFERENCES.md?plain=1#L714) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2299 (+12)](../DIFFERENCES.md?plain=1#L715) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2346](../DIFFERENCES.md?plain=1#L716) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2366](../DIFFERENCES.md?plain=1#L717) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2371](../DIFFERENCES.md?plain=1#L718) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2386](../DIFFERENCES.md?plain=1#L719) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:793 (+1)](../DIFFERENCES.md?plain=1#L759) |
| docs/command-matrix.csv | [BinomialDist](command-matrix.csv#L295) |
| docs/command-matrix.csv | [Bernoulli](command-matrix.csv#L296) |
| docs/command-matrix.csv | [InverseBinomial](command-matrix.csv#L297) |
| docs/command-matrix.csv | [InverseBinomialMinimumTrials](command-matrix.csv#L298) |
| docs/command-matrix.csv | [BetaDist](command-matrix.csv#L303) |
| docs/command-matrix.csv | [InverseBeta](command-matrix.csv#L304) |
| docs/command-matrix.csv | [HyperGeometric](command-matrix.csv#L313) |
| docs/command-matrix.csv | [InverseHyperGeometric](command-matrix.csv#L314) |
| docs/command-matrix.csv | [Pascal](command-matrix.csv#L315) |
| docs/command-matrix.csv | [InversePascal](command-matrix.csv#L316) |
| docs/command-matrix.csv | [Poisson](command-matrix.csv#L317) |
| docs/command-matrix.csv | [InversePoisson](command-matrix.csv#L318) |
| docs/command-matrix.csv | [Zipf](command-matrix.csv#L321) |
| docs/command-matrix.csv | [InverseZipf](command-matrix.csv#L322) |
| docs/command-matrix.csv | [Triangular](command-matrix.csv#L323) |
| docs/command-matrix.csv | [Uniform](command-matrix.csv#L324) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2294](../crates/geo-golden/t-pairs-gaps.toml#L569) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2299](../crates/geo-golden/t-pairs-gaps.toml#L577) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2300](../crates/geo-golden/t-pairs-gaps.toml#L585) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2301](../crates/geo-golden/t-pairs-gaps.toml#L593) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2302](../crates/geo-golden/t-pairs-gaps.toml#L601) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2303](../crates/geo-golden/t-pairs-gaps.toml#L609) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2304](../crates/geo-golden/t-pairs-gaps.toml#L617) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2305](../crates/geo-golden/t-pairs-gaps.toml#L625) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2306](../crates/geo-golden/t-pairs-gaps.toml#L633) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2307](../crates/geo-golden/t-pairs-gaps.toml#L641) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2308](../crates/geo-golden/t-pairs-gaps.toml#L649) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2309](../crates/geo-golden/t-pairs-gaps.toml#L657) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2310](../crates/geo-golden/t-pairs-gaps.toml#L665) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2311](../crates/geo-golden/t-pairs-gaps.toml#L673) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2346](../crates/geo-golden/t-pairs-gaps.toml#L681) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2366](../crates/geo-golden/t-pairs-gaps.toml#L689) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2371](../crates/geo-golden/t-pairs-gaps.toml#L697) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2386](../crates/geo-golden/t-pairs-gaps.toml#L705) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:793](../crates/geo-golden/t-pairs-gaps.toml#L1799) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:794](../crates/geo-golden/t-pairs-gaps.toml#L1807) |

## Step 2. Further statistics, charts and spreadsheet analysis

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [Spreadsheet one-variable analysis](../DIFFERENCES.md?plain=1#L353) |
| DIFFERENCES.md (prose) | [Data analysis preferences](../DIFFERENCES.md?plain=1#L448) |
| DIFFERENCES.md (prose) | [Unknown statistics tools](../DIFFERENCES.md?plain=1#L478) |
| DIFFERENCES.md (prose) | [Data analysis toolbar](../DIFFERENCES.md?plain=1#L481) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1711](../DIFFERENCES.md?plain=1#L649) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1775 (+4)](../DIFFERENCES.md?plain=1#L686) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1716](../DIFFERENCES.md?plain=1#L707) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1723](../DIFFERENCES.md?plain=1#L708) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1753](../DIFFERENCES.md?plain=1#L709) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1789 (+1)](../DIFFERENCES.md?plain=1#L710) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1834 (+6)](../DIFFERENCES.md?plain=1#L711) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2729](../DIFFERENCES.md?plain=1#L720) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2734](../DIFFERENCES.md?plain=1#L721) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3781](../DIFFERENCES.md?plain=1#L733) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3810](../DIFFERENCES.md?plain=1#L734) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3815](../DIFFERENCES.md?plain=1#L735) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3838](../DIFFERENCES.md?plain=1#L736) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3843](../DIFFERENCES.md?plain=1#L737) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4301 (+1)](../DIFFERENCES.md?plain=1#L738) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4364](../DIFFERENCES.md?plain=1#L740) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4543 (+1)](../DIFFERENCES.md?plain=1#L742) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4549 (+1)](../DIFFERENCES.md?plain=1#L743) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4642 (+1)](../DIFFERENCES.md?plain=1#L745) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4648](../DIFFERENCES.md?plain=1#L746) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4653 (+1)](../DIFFERENCES.md?plain=1#L747) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4911](../DIFFERENCES.md?plain=1#L749) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4916 (+1)](../DIFFERENCES.md?plain=1#L750) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4922 (+1)](../DIFFERENCES.md?plain=1#L751) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4928](../DIFFERENCES.md?plain=1#L752) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4933](../DIFFERENCES.md?plain=1#L753) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4938](../DIFFERENCES.md?plain=1#L754) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4943 (+1)](../DIFFERENCES.md?plain=1#L755) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4949 (+1)](../DIFFERENCES.md?plain=1#L756) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:669](../DIFFERENCES.md?plain=1#L758) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1184](../DIFFERENCES.md?plain=1#L768) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1784](../DIFFERENCES.md?plain=1#L770) |
| docs/command-matrix.csv | [StemPlot](command-matrix.csv#L208) |
| docs/command-matrix.csv | [FrequencyTable](command-matrix.csv#L212) |
| docs/command-matrix.csv | [ContingencyTable](command-matrix.csv#L217) |
| docs/command-matrix.csv | [MeanX](command-matrix.csv#L242) |
| docs/command-matrix.csv | [MeanY](command-matrix.csv#L243) |
| docs/command-matrix.csv | [SampleSDX](command-matrix.csv#L245) |
| docs/command-matrix.csv | [SampleSDY](command-matrix.csv#L246) |
| docs/command-matrix.csv | [SDX](command-matrix.csv#L247) |
| docs/command-matrix.csv | [SDY](command-matrix.csv#L248) |
| docs/command-matrix.csv | [FitPoly](command-matrix.csv#L251) |
| docs/command-matrix.csv | [FitExp](command-matrix.csv#L252) |
| docs/command-matrix.csv | [FitLog](command-matrix.csv#L253) |
| docs/command-matrix.csv | [FitPow](command-matrix.csv#L254) |
| docs/command-matrix.csv | [Fit](command-matrix.csv#L255) |
| docs/command-matrix.csv | [FitGrowth](command-matrix.csv#L256) |
| docs/command-matrix.csv | [FitSin](command-matrix.csv#L257) |
| docs/command-matrix.csv | [FitLogistic](command-matrix.csv#L258) |
| docs/command-matrix.csv | [SumSquaredErrors](command-matrix.csv#L259) |
| docs/command-matrix.csv | [RSquare](command-matrix.csv#L260) |
| docs/command-matrix.csv | [FitImplicit](command-matrix.csv#L263) |
| docs/command-matrix.csv | [TTest](command-matrix.csv#L265) |
| docs/command-matrix.csv | [ZProportionTest](command-matrix.csv#L266) |
| docs/command-matrix.csv | [ZProportion2Test](command-matrix.csv#L267) |
| docs/command-matrix.csv | [ZProportionEstimate](command-matrix.csv#L268) |
| docs/command-matrix.csv | [ZProportion2Estimate](command-matrix.csv#L269) |
| docs/command-matrix.csv | [ZMeanEstimate](command-matrix.csv#L270) |
| docs/command-matrix.csv | [ZMean2Estimate](command-matrix.csv#L271) |
| docs/command-matrix.csv | [ZMeanTest](command-matrix.csv#L272) |
| docs/command-matrix.csv | [ZMean2Test](command-matrix.csv#L273) |
| docs/command-matrix.csv | [TTestPaired](command-matrix.csv#L274) |
| docs/command-matrix.csv | [TTest2](command-matrix.csv#L275) |
| docs/command-matrix.csv | [TMeanEstimate](command-matrix.csv#L276) |
| docs/command-matrix.csv | [TMean2Estimate](command-matrix.csv#L277) |
| docs/command-matrix.csv | [ChiSquaredTest](command-matrix.csv#L278) |
| docs/command-matrix.csv | [ANOVA](command-matrix.csv#L279) |
| docs/command-matrix.csv | [var](command-matrix.csv#L468) |
| docs/command-matrix.csv | [cov](command-matrix.csv#L469) |
| docs/options-matrix.csv | [Data analysis view settings](options-matrix.csv#L134) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1184](../crates/geo-golden/t-pairs-gaps.toml#L145) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1711](../crates/geo-golden/t-pairs-gaps.toml#L257) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1716](../crates/geo-golden/t-pairs-gaps.toml#L265) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1723](../crates/geo-golden/t-pairs-gaps.toml#L281) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1753](../crates/geo-golden/t-pairs-gaps.toml#L297) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1775](../crates/geo-golden/t-pairs-gaps.toml#L321) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1777](../crates/geo-golden/t-pairs-gaps.toml#L329) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1778](../crates/geo-golden/t-pairs-gaps.toml#L337) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1779](../crates/geo-golden/t-pairs-gaps.toml#L345) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1782](../crates/geo-golden/t-pairs-gaps.toml#L361) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1784](../crates/geo-golden/t-pairs-gaps.toml#L369) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1789](../crates/geo-golden/t-pairs-gaps.toml#L377) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1790](../crates/geo-golden/t-pairs-gaps.toml#L385) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1834](../crates/geo-golden/t-pairs-gaps.toml#L401) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1839](../crates/geo-golden/t-pairs-gaps.toml#L409) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1844](../crates/geo-golden/t-pairs-gaps.toml#L425) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1848](../crates/geo-golden/t-pairs-gaps.toml#L433) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1853](../crates/geo-golden/t-pairs-gaps.toml#L441) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1858](../crates/geo-golden/t-pairs-gaps.toml#L449) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1862](../crates/geo-golden/t-pairs-gaps.toml#L457) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2729](../crates/geo-golden/t-pairs-gaps.toml#L809) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2734](../crates/geo-golden/t-pairs-gaps.toml#L817) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3781](../crates/geo-golden/t-pairs-gaps.toml#L1151) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3810](../crates/geo-golden/t-pairs-gaps.toml#L1159) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3815](../crates/geo-golden/t-pairs-gaps.toml#L1167) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3838](../crates/geo-golden/t-pairs-gaps.toml#L1175) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3843](../crates/geo-golden/t-pairs-gaps.toml#L1183) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4301](../crates/geo-golden/t-pairs-gaps.toml#L1415) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4306](../crates/geo-golden/t-pairs-gaps.toml#L1423) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4364](../crates/geo-golden/t-pairs-gaps.toml#L1439) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4543](../crates/geo-golden/t-pairs-gaps.toml#L1487) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4544](../crates/geo-golden/t-pairs-gaps.toml#L1495) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4549](../crates/geo-golden/t-pairs-gaps.toml#L1503) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4550](../crates/geo-golden/t-pairs-gaps.toml#L1511) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4642](../crates/geo-golden/t-pairs-gaps.toml#L1527) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4643](../crates/geo-golden/t-pairs-gaps.toml#L1535) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4648](../crates/geo-golden/t-pairs-gaps.toml#L1543) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4653](../crates/geo-golden/t-pairs-gaps.toml#L1551) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4654](../crates/geo-golden/t-pairs-gaps.toml#L1559) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4911](../crates/geo-golden/t-pairs-gaps.toml#L1623) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4916](../crates/geo-golden/t-pairs-gaps.toml#L1631) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4917](../crates/geo-golden/t-pairs-gaps.toml#L1639) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4922](../crates/geo-golden/t-pairs-gaps.toml#L1647) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4923](../crates/geo-golden/t-pairs-gaps.toml#L1655) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4928](../crates/geo-golden/t-pairs-gaps.toml#L1663) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4933](../crates/geo-golden/t-pairs-gaps.toml#L1671) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4938](../crates/geo-golden/t-pairs-gaps.toml#L1679) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4943](../crates/geo-golden/t-pairs-gaps.toml#L1687) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4944](../crates/geo-golden/t-pairs-gaps.toml#L1695) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4949](../crates/geo-golden/t-pairs-gaps.toml#L1703) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4950](../crates/geo-golden/t-pairs-gaps.toml#L1711) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:669](../crates/geo-golden/t-pairs-gaps.toml#L1759) |

## Step 3. Probability calculator

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [Probability calculator preferences](../DIFFERENCES.md?plain=1#L449) |
| DIFFERENCES.md (prose) | [Sidebar Probability perspective](../DIFFERENCES.md?plain=1#L451) |
| DIFFERENCES.md (prose) | [Probability calculator toolbar](../DIFFERENCES.md?plain=1#L480) |
| DIFFERENCES.md (prose) | [Ctrl+Shift+P](../DIFFERENCES.md?plain=1#L510) |
| docs/mode-matrix.csv | [MODE_PROBABILITY_CALCULATOR / 66](mode-matrix.csv#L66) |
| docs/options-matrix.csv | [Probability calculator](options-matrix.csv#L129) |

## Step 4. CAS and the CAS toolbar

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [Function equality in set operators](../DIFFERENCES.md?plain=1#L22) |
| DIFFERENCES.md (prose) | [`AreEqual(any, any)`](../DIFFERENCES.md?plain=1#L126) |
| DIFFERENCES.md (prose) | [`Intersect(curve, curve)` without seeds](../DIFFERENCES.md?plain=1#L148) |
| DIFFERENCES.md (prose) | [`LocusEquation(boolean, point)`](../DIFFERENCES.md?plain=1#L160) |
| DIFFERENCES.md (prose) | [`Derivative` of anything that is no polynomial](../DIFFERENCES.md?plain=1#L170) |
| DIFFERENCES.md (prose) | [`Integral(function)` of anything that is no polynomial, and the definite `Integral`, `IntegralBetween` and `NIntegral` with an infinite bound or an endpoint where the function is undefined or infinite](../DIFFERENCES.md?plain=1#L171) |
| DIFFERENCES.md (prose) | [`SolveODE(function)` and `SolveODE(function, point)`](../DIFFERENCES.md?plain=1#L172) |
| DIFFERENCES.md (prose) | [`Normal(mean, deviation, x)` and its cumulative flag](../DIFFERENCES.md?plain=1#L183) |
| DIFFERENCES.md (prose) | [`Exponential` and `InverseExponential`](../DIFFERENCES.md?plain=1#L184) |
| DIFFERENCES.md (prose) | [`Cauchy` and `InverseCauchy`](../DIFFERENCES.md?plain=1#L185) |
| DIFFERENCES.md (prose) | [`Logistic` and `InverseLogistic`](../DIFFERENCES.md?plain=1#L186) |
| DIFFERENCES.md (prose) | [`LogNormal` and `InverseLogNormal`](../DIFFERENCES.md?plain=1#L188) |
| DIFFERENCES.md (prose) | [`Weibull` and `InverseWeibull`](../DIFFERENCES.md?plain=1#L189) |
| DIFFERENCES.md (prose) | [`Gamma` and `InverseGamma`](../DIFFERENCES.md?plain=1#L190) |
| DIFFERENCES.md (prose) | [`ChiSquared` and `InverseChiSquared`](../DIFFERENCES.md?plain=1#L191) |
| DIFFERENCES.md (prose) | [`Erlang`](../DIFFERENCES.md?plain=1#L192) |
| DIFFERENCES.md (prose) | [`TDistribution` and `InverseTDistribution`](../DIFFERENCES.md?plain=1#L193) |
| DIFFERENCES.md (prose) | [`FDistribution` and `InverseFDistribution`](../DIFFERENCES.md?plain=1#L194) |
| DIFFERENCES.md (prose) | [`SurdText(number, list)`](../DIFFERENCES.md?plain=1#L205) |
| DIFFERENCES.md (prose) | [Polynomial `Factors` and rational-function `CommonDenominator`](../DIFFERENCES.md?plain=1#L212) |
| DIFFERENCES.md (prose) | [`Expand(function)`, `Simplify(function)`, `Simplify(number)`, `Factor(function)`](../DIFFERENCES.md?plain=1#L236) |
| DIFFERENCES.md (prose) | [`IFactor(function)`](../DIFFERENCES.md?plain=1#L237) |
| DIFFERENCES.md (prose) | [CAS-view rows requiring Giac](../DIFFERENCES.md?plain=1#L238) |
| DIFFERENCES.md (prose) | [Failed CAS calls with the `giac` feature (docs/cas-giac.md, "Backends and failures")](../DIFFERENCES.md?plain=1#L239) |
| DIFFERENCES.md (prose) | [`Solve(function, any)`, `Solutions(function, any)`, `NSolve(function, any)`, `NSolutions(function, any)`, `NSolve(line, any)`, `NSolutions(line, any)`, `NSolve(conic, any)`, `NSolutions(conic, any)`, `NSolutions(implicit, any)`, `NSolutions(list, any)`, `NSolve(implicit, any)`, `NSolve(list, any)`, `Solutions(line, any)`, `Solutions(conic, any)`, `Solutions(implicit, any)`, `Solutions(list, any)`, `Solve(line, any)`, `Solve(conic, any)`, `Solve(implicit, any)`, `Solve(list, any)` with the `giac` feature](../DIFFERENCES.md?plain=1#L240) |
| DIFFERENCES.md (prose) | [`CompleteSquare(function)`, `IsFactored(function)`, `IsFactored(number)`](../DIFFERENCES.md?plain=1#L241) |
| DIFFERENCES.md (prose) | [`Solve(list, any)`](../DIFFERENCES.md?plain=1#L242) |
| DIFFERENCES.md (prose) | [`Solutions(list, any)`](../DIFFERENCES.md?plain=1#L243) |
| DIFFERENCES.md (prose) | [`NSolve(list, any)`](../DIFFERENCES.md?plain=1#L244) |
| DIFFERENCES.md (prose) | [`NSolutions(list, any)`](../DIFFERENCES.md?plain=1#L245) |
| DIFFERENCES.md (prose) | [Solve result form](../DIFFERENCES.md?plain=1#L246) |
| DIFFERENCES.md (prose) | [Other symbolic argument types](../DIFFERENCES.md?plain=1#L247) |
| DIFFERENCES.md (prose) | [CAS arithmetic and work limits](../DIFFERENCES.md?plain=1#L248) |
| DIFFERENCES.md (prose) | [CAS assignments (`casview-closing-001`)](../DIFFERENCES.md?plain=1#L261) |
| DIFFERENCES.md (prose) | [CAS whitespace (`casview-closing-007`, `-008`, `-009`)](../DIFFERENCES.md?plain=1#L262) |
| DIFFERENCES.md (prose) | [CAS work limits (`casview-closing-008`, `-009`, `-011`)](../DIFFERENCES.md?plain=1#L263) |
| DIFFERENCES.md (prose) | [CAS file presentation](../DIFFERENCES.md?plain=1#L264) |
| DIFFERENCES.md (prose) | [`ComplexRoot(function)` with CAS-dependent expansion](../DIFFERENCES.md?plain=1#L270) |
| DIFFERENCES.md (prose) | [`Asymptote(function)`](../DIFFERENCES.md?plain=1#L272) |
| DIFFERENCES.md (prose) | [`RemovableDiscontinuity(function)`](../DIFFERENCES.md?plain=1#L273) |
| DIFFERENCES.md (prose) | [`CommonDenominator(function, function)`](../DIFFERENCES.md?plain=1#L336) |
| DIFFERENCES.md (prose) | [Ancillary CAS properties](../DIFFERENCES.md?plain=1#L350) |
| DIFFERENCES.md (prose) | [Rows of CAS cells](../DIFFERENCES.md?plain=1#L383) |
| DIFFERENCES.md (prose) | [Unknown CAS tools](../DIFFERENCES.md?plain=1#L476) |
| DIFFERENCES.md (prose) | [CAS toolbar](../DIFFERENCES.md?plain=1#L479) |
| DIFFERENCES.md (Golden corpus gap families) | [setops-cas-001](../DIFFERENCES.md?plain=1#L601) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-assume-001 (+66)](../DIFFERENCES.md?plain=1#L603) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-coefficient-001 (+111)](../DIFFERENCES.md?plain=1#L604) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-conic-009 (+122)](../DIFFERENCES.md?plain=1#L605) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-conic-058 (+79)](../DIFFERENCES.md?plain=1#L606) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-curve-001 (+52)](../DIFFERENCES.md?plain=1#L607) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-degree-001 (+5)](../DIFFERENCES.md?plain=1#L608) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-implicit-001 (+35)](../DIFFERENCES.md?plain=1#L609) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-literal-001](../DIFFERENCES.md?plain=1#L610) |
| DIFFERENCES.md (Golden corpus gap families) | [cas-numeric-003](../DIFFERENCES.md?plain=1#L611) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-closing-004](../DIFFERENCES.md?plain=1#L612) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-lastcommands-001](../DIFFERENCES.md?plain=1#L613) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-lastround-006](../DIFFERENCES.md?plain=1#L614) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-001](../DIFFERENCES.md?plain=1#L615) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-002](../DIFFERENCES.md?plain=1#L616) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-003](../DIFFERENCES.md?plain=1#L617) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-004](../DIFFERENCES.md?plain=1#L618) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-005](../DIFFERENCES.md?plain=1#L619) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-006](../DIFFERENCES.md?plain=1#L620) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-007](../DIFFERENCES.md?plain=1#L621) |
| DIFFERENCES.md (Golden corpus gap families) | [cascell-stackclose-008](../DIFFERENCES.md?plain=1#L622) |
| DIFFERENCES.md (Golden corpus gap families) | [casview-closing-001](../DIFFERENCES.md?plain=1#L623) |
| DIFFERENCES.md (Golden corpus gap families) | [casview-closing-007](../DIFFERENCES.md?plain=1#L624) |
| DIFFERENCES.md (Golden corpus gap families) | [casview-closing-008](../DIFFERENCES.md?plain=1#L625) |
| DIFFERENCES.md (Golden corpus gap families) | [casview-closing-009](../DIFFERENCES.md?plain=1#L626) |
| DIFFERENCES.md (Golden corpus gap families) | [curvepairs-bounded-001 (+12)](../DIFFERENCES.md?plain=1#L627) |
| DIFFERENCES.md (Golden corpus gap families) | [odesymbolic-cas-001 (+26)](../DIFFERENCES.md?plain=1#L637) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:105](../DIFFERENCES.md?plain=1#L656) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:117](../DIFFERENCES.md?plain=1#L657) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:142](../DIFFERENCES.md?plain=1#L658) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:148](../DIFFERENCES.md?plain=1#L659) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:194](../DIFFERENCES.md?plain=1#L660) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:99](../DIFFERENCES.md?plain=1#L661) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1643](../DIFFERENCES.md?plain=1#L662) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:154 (+3)](../DIFFERENCES.md?plain=1#L675) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:211](../DIFFERENCES.md?plain=1#L676) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:216](../DIFFERENCES.md?plain=1#L677) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:63](../DIFFERENCES.md?plain=1#L678) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:69](../DIFFERENCES.md?plain=1#L679) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:111](../DIFFERENCES.md?plain=1#L687) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:130](../DIFFERENCES.md?plain=1#L688) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:187 (+1)](../DIFFERENCES.md?plain=1#L689) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:200 (+1)](../DIFFERENCES.md?plain=1#L690) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:75](../DIFFERENCES.md?plain=1#L691) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1244](../DIFFERENCES.md?plain=1#L693) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1281](../DIFFERENCES.md?plain=1#L694) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1649](../DIFFERENCES.md?plain=1#L695) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:136](../DIFFERENCES.md?plain=1#L761) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:178](../DIFFERENCES.md?plain=1#L762) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:206](../DIFFERENCES.md?plain=1#L763) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:230](../DIFFERENCES.md?plain=1#L792) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2059](../DIFFERENCES.md?plain=1#L796) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:223](../DIFFERENCES.md?plain=1#L799) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:222](../DIFFERENCES.md?plain=1#L800) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsUsingMockedCasTest.java:224](../DIFFERENCES.md?plain=1#L801) |
| docs/command-matrix.csv | [TaylorSeries](command-matrix.csv#L125) |
| docs/command-matrix.csv | [Limit](command-matrix.csv#L128) |
| docs/command-matrix.csv | [LimitBelow](command-matrix.csv#L129) |
| docs/command-matrix.csv | [LimitAbove](command-matrix.csv#L130) |
| docs/command-matrix.csv | [PartialFractions](command-matrix.csv#L134) |
| docs/command-matrix.csv | [ImplicitDerivative](command-matrix.csv#L149) |
| docs/command-matrix.csv | [TaylorPolynomial](command-matrix.csv#L455) |
| docs/command-matrix.csv | [CSolutions](command-matrix.csv#L517) |
| docs/command-matrix.csv | [CSolve](command-matrix.csv#L518) |
| docs/command-matrix.csv | [Evaluate](command-matrix.csv#L529) |
| docs/command-matrix.csv | [TrigExpand](command-matrix.csv#L548) |
| docs/command-matrix.csv | [TrigSimplify](command-matrix.csv#L549) |
| docs/command-matrix.csv | [TrigCombine](command-matrix.csv#L550) |
| docs/command-matrix.csv | [CASLoaded](command-matrix.csv#L553) |
| docs/mode-matrix.csv | [MODE_CAS_EVALUATE / 1001](mode-matrix.csv#L106) |
| docs/mode-matrix.csv | [MODE_CAS_NUMERIC / 1002](mode-matrix.csv#L107) |
| docs/mode-matrix.csv | [MODE_CAS_KEEP_INPUT / 1003](mode-matrix.csv#L108) |
| docs/mode-matrix.csv | [MODE_CAS_EXPAND / 1004](mode-matrix.csv#L109) |
| docs/mode-matrix.csv | [MODE_CAS_FACTOR / 1005](mode-matrix.csv#L110) |
| docs/mode-matrix.csv | [MODE_CAS_SUBSTITUTE / 1006](mode-matrix.csv#L111) |
| docs/mode-matrix.csv | [MODE_CAS_SOLVE / 1007](mode-matrix.csv#L112) |
| docs/mode-matrix.csv | [MODE_CAS_DERIVATIVE / 1008](mode-matrix.csv#L113) |
| docs/mode-matrix.csv | [MODE_CAS_INTEGRAL / 1009](mode-matrix.csv#L114) |
| docs/mode-matrix.csv | [MODE_CAS_NUMERICAL_SOLVE / 1010](mode-matrix.csv#L115) |
| docs/options-matrix.csv | [CAS view](options-matrix.csv#L128) |
| crates/geo-golden/known-gaps.toml | [cas-coefficient-001](../crates/geo-golden/known-gaps.toml#L71) |
| crates/geo-golden/known-gaps.toml | [cas-coefficient-002](../crates/geo-golden/known-gaps.toml#L79) |
| crates/geo-golden/known-gaps.toml | [cas-coefficient-003](../crates/geo-golden/known-gaps.toml#L87) |
| crates/geo-golden/known-gaps.toml | [cas-coefficient-004](../crates/geo-golden/known-gaps.toml#L95) |
| crates/geo-golden/known-gaps.toml | [cas-coefficient-005](../crates/geo-golden/known-gaps.toml#L103) |
| crates/geo-golden/known-gaps.toml | [cas-conic-009](../crates/geo-golden/known-gaps.toml#L111) |
| crates/geo-golden/known-gaps.toml | [cas-conic-010](../crates/geo-golden/known-gaps.toml#L118) |
| crates/geo-golden/known-gaps.toml | [cas-conic-012](../crates/geo-golden/known-gaps.toml#L125) |
| crates/geo-golden/known-gaps.toml | [cas-conic-014](../crates/geo-golden/known-gaps.toml#L133) |
| crates/geo-golden/known-gaps.toml | [cas-conic-015](../crates/geo-golden/known-gaps.toml#L141) |
| crates/geo-golden/known-gaps.toml | [cas-conic-016](../crates/geo-golden/known-gaps.toml#L149) |
| crates/geo-golden/known-gaps.toml | [cas-conic-017](../crates/geo-golden/known-gaps.toml#L157) |
| crates/geo-golden/known-gaps.toml | [cas-conic-018](../crates/geo-golden/known-gaps.toml#L165) |
| crates/geo-golden/known-gaps.toml | [cas-conic-019](../crates/geo-golden/known-gaps.toml#L173) |
| crates/geo-golden/known-gaps.toml | [cas-conic-020](../crates/geo-golden/known-gaps.toml#L181) |
| crates/geo-golden/known-gaps.toml | [cas-conic-021](../crates/geo-golden/known-gaps.toml#L189) |
| crates/geo-golden/known-gaps.toml | [cas-conic-022](../crates/geo-golden/known-gaps.toml#L197) |
| crates/geo-golden/known-gaps.toml | [cas-conic-023](../crates/geo-golden/known-gaps.toml#L205) |
| crates/geo-golden/known-gaps.toml | [cas-conic-024](../crates/geo-golden/known-gaps.toml#L213) |
| crates/geo-golden/known-gaps.toml | [cas-conic-025](../crates/geo-golden/known-gaps.toml#L221) |
| crates/geo-golden/known-gaps.toml | [cas-conic-026](../crates/geo-golden/known-gaps.toml#L229) |
| crates/geo-golden/known-gaps.toml | [cas-conic-027](../crates/geo-golden/known-gaps.toml#L237) |
| crates/geo-golden/known-gaps.toml | [cas-conic-028](../crates/geo-golden/known-gaps.toml#L245) |
| crates/geo-golden/known-gaps.toml | [cas-conic-029](../crates/geo-golden/known-gaps.toml#L253) |
| crates/geo-golden/known-gaps.toml | [cas-conic-030](../crates/geo-golden/known-gaps.toml#L261) |
| crates/geo-golden/known-gaps.toml | [cas-conic-031](../crates/geo-golden/known-gaps.toml#L269) |
| crates/geo-golden/known-gaps.toml | [cas-conic-032](../crates/geo-golden/known-gaps.toml#L277) |
| crates/geo-golden/known-gaps.toml | [cas-conic-033](../crates/geo-golden/known-gaps.toml#L285) |
| crates/geo-golden/known-gaps.toml | [cas-conic-034](../crates/geo-golden/known-gaps.toml#L293) |
| crates/geo-golden/known-gaps.toml | [cas-conic-035](../crates/geo-golden/known-gaps.toml#L301) |
| crates/geo-golden/known-gaps.toml | [cas-conic-036](../crates/geo-golden/known-gaps.toml#L309) |
| crates/geo-golden/known-gaps.toml | [cas-conic-037](../crates/geo-golden/known-gaps.toml#L316) |
| crates/geo-golden/known-gaps.toml | [cas-conic-038](../crates/geo-golden/known-gaps.toml#L323) |
| crates/geo-golden/known-gaps.toml | [cas-conic-039](../crates/geo-golden/known-gaps.toml#L330) |
| crates/geo-golden/known-gaps.toml | [cas-conic-040](../crates/geo-golden/known-gaps.toml#L337) |
| crates/geo-golden/known-gaps.toml | [cas-conic-041](../crates/geo-golden/known-gaps.toml#L345) |
| crates/geo-golden/known-gaps.toml | [cas-conic-042](../crates/geo-golden/known-gaps.toml#L352) |
| crates/geo-golden/known-gaps.toml | [cas-conic-043](../crates/geo-golden/known-gaps.toml#L359) |
| crates/geo-golden/known-gaps.toml | [cas-conic-044](../crates/geo-golden/known-gaps.toml#L366) |
| crates/geo-golden/known-gaps.toml | [cas-conic-045](../crates/geo-golden/known-gaps.toml#L373) |
| crates/geo-golden/known-gaps.toml | [cas-conic-046](../crates/geo-golden/known-gaps.toml#L380) |
| crates/geo-golden/known-gaps.toml | [cas-conic-047](../crates/geo-golden/known-gaps.toml#L387) |
| crates/geo-golden/known-gaps.toml | [cas-conic-048](../crates/geo-golden/known-gaps.toml#L394) |
| crates/geo-golden/known-gaps.toml | [cas-conic-049](../crates/geo-golden/known-gaps.toml#L402) |
| crates/geo-golden/known-gaps.toml | [cas-conic-050](../crates/geo-golden/known-gaps.toml#L410) |
| crates/geo-golden/known-gaps.toml | [cas-conic-051](../crates/geo-golden/known-gaps.toml#L417) |
| crates/geo-golden/known-gaps.toml | [cas-conic-052](../crates/geo-golden/known-gaps.toml#L424) |
| crates/geo-golden/known-gaps.toml | [cas-conic-054](../crates/geo-golden/known-gaps.toml#L432) |
| crates/geo-golden/known-gaps.toml | [cas-conic-056](../crates/geo-golden/known-gaps.toml#L439) |
| crates/geo-golden/known-gaps.toml | [cas-conic-057](../crates/geo-golden/known-gaps.toml#L446) |
| crates/geo-golden/known-gaps.toml | [cas-conic-058](../crates/geo-golden/known-gaps.toml#L454) |
| crates/geo-golden/known-gaps.toml | [cas-conic-059](../crates/geo-golden/known-gaps.toml#L462) |
| crates/geo-golden/known-gaps.toml | [cas-conic-060](../crates/geo-golden/known-gaps.toml#L470) |
| crates/geo-golden/known-gaps.toml | [cas-curve-001](../crates/geo-golden/known-gaps.toml#L478) |
| crates/geo-golden/known-gaps.toml | [cas-curve-002](../crates/geo-golden/known-gaps.toml#L486) |
| crates/geo-golden/known-gaps.toml | [cas-curve-003](../crates/geo-golden/known-gaps.toml#L494) |
| crates/geo-golden/known-gaps.toml | [cas-curve-004](../crates/geo-golden/known-gaps.toml#L502) |
| crates/geo-golden/known-gaps.toml | [cas-curve-005](../crates/geo-golden/known-gaps.toml#L510) |
| crates/geo-golden/known-gaps.toml | [cas-curve-006](../crates/geo-golden/known-gaps.toml#L518) |
| crates/geo-golden/known-gaps.toml | [cas-curve-007](../crates/geo-golden/known-gaps.toml#L526) |
| crates/geo-golden/known-gaps.toml | [cas-curve-008](../crates/geo-golden/known-gaps.toml#L534) |
| crates/geo-golden/known-gaps.toml | [cas-curve-009](../crates/geo-golden/known-gaps.toml#L542) |
| crates/geo-golden/known-gaps.toml | [cas-curve-010](../crates/geo-golden/known-gaps.toml#L550) |
| crates/geo-golden/known-gaps.toml | [cas-curve-011](../crates/geo-golden/known-gaps.toml#L558) |
| crates/geo-golden/known-gaps.toml | [cas-curve-012](../crates/geo-golden/known-gaps.toml#L566) |
| crates/geo-golden/known-gaps.toml | [cas-curve-013](../crates/geo-golden/known-gaps.toml#L574) |
| crates/geo-golden/known-gaps.toml | [cas-curve-014](../crates/geo-golden/known-gaps.toml#L582) |
| crates/geo-golden/known-gaps.toml | [cas-curve-015](../crates/geo-golden/known-gaps.toml#L590) |
| crates/geo-golden/known-gaps.toml | [cas-curve-016](../crates/geo-golden/known-gaps.toml#L598) |
| crates/geo-golden/known-gaps.toml | [cas-curve-017](../crates/geo-golden/known-gaps.toml#L606) |
| crates/geo-golden/known-gaps.toml | [cas-curve-018](../crates/geo-golden/known-gaps.toml#L614) |
| crates/geo-golden/known-gaps.toml | [cas-curve-019](../crates/geo-golden/known-gaps.toml#L622) |
| crates/geo-golden/known-gaps.toml | [cas-curve-020](../crates/geo-golden/known-gaps.toml#L630) |
| crates/geo-golden/known-gaps.toml | [cas-curve-021](../crates/geo-golden/known-gaps.toml#L638) |
| crates/geo-golden/known-gaps.toml | [cas-curve-022](../crates/geo-golden/known-gaps.toml#L646) |
| crates/geo-golden/known-gaps.toml | [cas-curve-023](../crates/geo-golden/known-gaps.toml#L654) |
| crates/geo-golden/known-gaps.toml | [cas-curve-024](../crates/geo-golden/known-gaps.toml#L662) |
| crates/geo-golden/known-gaps.toml | [cas-curve-025](../crates/geo-golden/known-gaps.toml#L670) |
| crates/geo-golden/known-gaps.toml | [cas-curve-026](../crates/geo-golden/known-gaps.toml#L678) |
| crates/geo-golden/known-gaps.toml | [cas-curve-027](../crates/geo-golden/known-gaps.toml#L686) |
| crates/geo-golden/known-gaps.toml | [cas-curve-028](../crates/geo-golden/known-gaps.toml#L694) |
| crates/geo-golden/known-gaps.toml | [cas-curve-029](../crates/geo-golden/known-gaps.toml#L702) |
| crates/geo-golden/known-gaps.toml | [cas-degree-001](../crates/geo-golden/known-gaps.toml#L710) |
| crates/geo-golden/known-gaps.toml | [cas-degree-002](../crates/geo-golden/known-gaps.toml#L718) |
| crates/geo-golden/known-gaps.toml | [cas-degree-003](../crates/geo-golden/known-gaps.toml#L725) |
| crates/geo-golden/known-gaps.toml | [cas-degree-004](../crates/geo-golden/known-gaps.toml#L733) |
| crates/geo-golden/known-gaps.toml | [cas-edge-001](../crates/geo-golden/known-gaps.toml#L741) |
| crates/geo-golden/known-gaps.toml | [cas-edge-002](../crates/geo-golden/known-gaps.toml#L749) |
| crates/geo-golden/known-gaps.toml | [cas-edge-003](../crates/geo-golden/known-gaps.toml#L757) |
| crates/geo-golden/known-gaps.toml | [cas-edge-004](../crates/geo-golden/known-gaps.toml#L765) |
| crates/geo-golden/known-gaps.toml | [cas-edge-006](../crates/geo-golden/known-gaps.toml#L772) |
| crates/geo-golden/known-gaps.toml | [cas-edge-007](../crates/geo-golden/known-gaps.toml#L779) |
| crates/geo-golden/known-gaps.toml | [cas-edge-008](../crates/geo-golden/known-gaps.toml#L787) |
| crates/geo-golden/known-gaps.toml | [cas-edge-011](../crates/geo-golden/known-gaps.toml#L795) |
| crates/geo-golden/known-gaps.toml | [cas-edge-012](../crates/geo-golden/known-gaps.toml#L803) |
| crates/geo-golden/known-gaps.toml | [cas-edge-014](../crates/geo-golden/known-gaps.toml#L810) |
| crates/geo-golden/known-gaps.toml | [cas-edge-015](../crates/geo-golden/known-gaps.toml#L818) |
| crates/geo-golden/known-gaps.toml | [cas-edge-019](../crates/geo-golden/known-gaps.toml#L825) |
| crates/geo-golden/known-gaps.toml | [cas-edge-020](../crates/geo-golden/known-gaps.toml#L833) |
| crates/geo-golden/known-gaps.toml | [cas-edge-021](../crates/geo-golden/known-gaps.toml#L841) |
| crates/geo-golden/known-gaps.toml | [cas-edge-022](../crates/geo-golden/known-gaps.toml#L849) |
| crates/geo-golden/known-gaps.toml | [cas-family-001](../crates/geo-golden/known-gaps.toml#L857) |
| crates/geo-golden/known-gaps.toml | [cas-family-002](../crates/geo-golden/known-gaps.toml#L864) |
| crates/geo-golden/known-gaps.toml | [cas-family-003](../crates/geo-golden/known-gaps.toml#L871) |
| crates/geo-golden/known-gaps.toml | [cas-freevariable-005](../crates/geo-golden/known-gaps.toml#L879) |
| crates/geo-golden/known-gaps.toml | [cas-freevariable-006](../crates/geo-golden/known-gaps.toml#L887) |
| crates/geo-golden/known-gaps.toml | [cas-freevariable-007](../crates/geo-golden/known-gaps.toml#L895) |
| crates/geo-golden/known-gaps.toml | [cas-freevariable-008](../crates/geo-golden/known-gaps.toml#L903) |
| crates/geo-golden/known-gaps.toml | [cas-freevariable-009](../crates/geo-golden/known-gaps.toml#L910) |
| crates/geo-golden/known-gaps.toml | [cas-freevariable-010](../crates/geo-golden/known-gaps.toml#L917) |
| crates/geo-golden/known-gaps.toml | [cas-freevariable-011](../crates/geo-golden/known-gaps.toml#L924) |
| crates/geo-golden/known-gaps.toml | [cas-hint-005](../crates/geo-golden/known-gaps.toml#L931) |
| crates/geo-golden/known-gaps.toml | [cas-hint-006](../crates/geo-golden/known-gaps.toml#L939) |
| crates/geo-golden/known-gaps.toml | [cas-hint-009](../crates/geo-golden/known-gaps.toml#L947) |
| crates/geo-golden/known-gaps.toml | [cas-hint-010](../crates/geo-golden/known-gaps.toml#L955) |
| crates/geo-golden/known-gaps.toml | [cas-hint-013](../crates/geo-golden/known-gaps.toml#L963) |
| crates/geo-golden/known-gaps.toml | [cas-hint-014](../crates/geo-golden/known-gaps.toml#L970) |
| crates/geo-golden/known-gaps.toml | [cas-hint-015](../crates/geo-golden/known-gaps.toml#L977) |
| crates/geo-golden/known-gaps.toml | [cas-hint-016](../crates/geo-golden/known-gaps.toml#L984) |
| crates/geo-golden/known-gaps.toml | [cas-hint-017](../crates/geo-golden/known-gaps.toml#L992) |
| crates/geo-golden/known-gaps.toml | [cas-hint-018](../crates/geo-golden/known-gaps.toml#L1000) |
| crates/geo-golden/known-gaps.toml | [cas-hint-019](../crates/geo-golden/known-gaps.toml#L1008) |
| crates/geo-golden/known-gaps.toml | [cas-hint-020](../crates/geo-golden/known-gaps.toml#L1016) |
| crates/geo-golden/known-gaps.toml | [cas-hint-021](../crates/geo-golden/known-gaps.toml#L1024) |
| crates/geo-golden/known-gaps.toml | [cas-hint-022](../crates/geo-golden/known-gaps.toml#L1032) |
| crates/geo-golden/known-gaps.toml | [cas-hint-023](../crates/geo-golden/known-gaps.toml#L1040) |
| crates/geo-golden/known-gaps.toml | [cas-hint-024](../crates/geo-golden/known-gaps.toml#L1048) |
| crates/geo-golden/known-gaps.toml | [cas-hint-025](../crates/geo-golden/known-gaps.toml#L1056) |
| crates/geo-golden/known-gaps.toml | [cas-hint-026](../crates/geo-golden/known-gaps.toml#L1064) |
| crates/geo-golden/known-gaps.toml | [cas-hint-027](../crates/geo-golden/known-gaps.toml#L1072) |
| crates/geo-golden/known-gaps.toml | [cas-hint-028](../crates/geo-golden/known-gaps.toml#L1079) |
| crates/geo-golden/known-gaps.toml | [cas-hint-029](../crates/geo-golden/known-gaps.toml#L1086) |
| crates/geo-golden/known-gaps.toml | [cas-hintobject-001](../crates/geo-golden/known-gaps.toml#L1093) |
| crates/geo-golden/known-gaps.toml | [cas-hintobject-002](../crates/geo-golden/known-gaps.toml#L1100) |
| crates/geo-golden/known-gaps.toml | [cas-hintobject-003](../crates/geo-golden/known-gaps.toml#L1107) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-001](../crates/geo-golden/known-gaps.toml#L1114) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-002](../crates/geo-golden/known-gaps.toml#L1122) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-003](../crates/geo-golden/known-gaps.toml#L1130) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-004](../crates/geo-golden/known-gaps.toml#L1138) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-005](../crates/geo-golden/known-gaps.toml#L1146) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-006](../crates/geo-golden/known-gaps.toml#L1154) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-007](../crates/geo-golden/known-gaps.toml#L1162) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-008](../crates/geo-golden/known-gaps.toml#L1170) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-009](../crates/geo-golden/known-gaps.toml#L1178) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-010](../crates/geo-golden/known-gaps.toml#L1186) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-011](../crates/geo-golden/known-gaps.toml#L1194) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-012](../crates/geo-golden/known-gaps.toml#L1202) |
| crates/geo-golden/known-gaps.toml | [cas-implicit-013](../crates/geo-golden/known-gaps.toml#L1210) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-001](../crates/geo-golden/known-gaps.toml#L1218) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-002](../crates/geo-golden/known-gaps.toml#L1226) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-003](../crates/geo-golden/known-gaps.toml#L1234) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-004](../crates/geo-golden/known-gaps.toml#L1242) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-005](../crates/geo-golden/known-gaps.toml#L1250) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-006](../crates/geo-golden/known-gaps.toml#L1258) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-007](../crates/geo-golden/known-gaps.toml#L1266) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-008](../crates/geo-golden/known-gaps.toml#L1274) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-009](../crates/geo-golden/known-gaps.toml#L1282) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-010](../crates/geo-golden/known-gaps.toml#L1290) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-011](../crates/geo-golden/known-gaps.toml#L1298) |
| crates/geo-golden/known-gaps.toml | [cas-implicitrewrite-012](../crates/geo-golden/known-gaps.toml#L1306) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-001](../crates/geo-golden/known-gaps.toml#L1314) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-002](../crates/geo-golden/known-gaps.toml#L1322) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-003](../crates/geo-golden/known-gaps.toml#L1330) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-004](../crates/geo-golden/known-gaps.toml#L1338) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-005](../crates/geo-golden/known-gaps.toml#L1346) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-006](../crates/geo-golden/known-gaps.toml#L1354) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-007](../crates/geo-golden/known-gaps.toml#L1362) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-008](../crates/geo-golden/known-gaps.toml#L1370) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-009](../crates/geo-golden/known-gaps.toml#L1378) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-010](../crates/geo-golden/known-gaps.toml#L1386) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-011](../crates/geo-golden/known-gaps.toml#L1394) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-012](../crates/geo-golden/known-gaps.toml#L1402) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-013](../crates/geo-golden/known-gaps.toml#L1410) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-014](../crates/geo-golden/known-gaps.toml#L1418) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-015](../crates/geo-golden/known-gaps.toml#L1426) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-016](../crates/geo-golden/known-gaps.toml#L1434) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-017](../crates/geo-golden/known-gaps.toml#L1442) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-018](../crates/geo-golden/known-gaps.toml#L1450) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-019](../crates/geo-golden/known-gaps.toml#L1458) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-020](../crates/geo-golden/known-gaps.toml#L1466) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-021](../crates/geo-golden/known-gaps.toml#L1474) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-022](../crates/geo-golden/known-gaps.toml#L1482) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-023](../crates/geo-golden/known-gaps.toml#L1490) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-024](../crates/geo-golden/known-gaps.toml#L1498) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-025](../crates/geo-golden/known-gaps.toml#L1506) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-026](../crates/geo-golden/known-gaps.toml#L1514) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-027](../crates/geo-golden/known-gaps.toml#L1522) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-028](../crates/geo-golden/known-gaps.toml#L1530) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-029](../crates/geo-golden/known-gaps.toml#L1538) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-030](../crates/geo-golden/known-gaps.toml#L1546) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-039](../crates/geo-golden/known-gaps.toml#L1554) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-040](../crates/geo-golden/known-gaps.toml#L1561) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-041](../crates/geo-golden/known-gaps.toml#L1568) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-042](../crates/geo-golden/known-gaps.toml#L1575) |
| crates/geo-golden/known-gaps.toml | [cas-magnitude-043](../crates/geo-golden/known-gaps.toml#L1582) |
| crates/geo-golden/known-gaps.toml | [cas-name-001](../crates/geo-golden/known-gaps.toml#L1590) |
| crates/geo-golden/known-gaps.toml | [cas-name-002](../crates/geo-golden/known-gaps.toml#L1597) |
| crates/geo-golden/known-gaps.toml | [cas-name-003](../crates/geo-golden/known-gaps.toml#L1605) |
| crates/geo-golden/known-gaps.toml | [cas-name-004](../crates/geo-golden/known-gaps.toml#L1613) |
| crates/geo-golden/known-gaps.toml | [cas-name-005](../crates/geo-golden/known-gaps.toml#L1620) |
| crates/geo-golden/known-gaps.toml | [cas-name-006](../crates/geo-golden/known-gaps.toml#L1628) |
| crates/geo-golden/known-gaps.toml | [cas-name-007](../crates/geo-golden/known-gaps.toml#L1636) |
| crates/geo-golden/known-gaps.toml | [cas-name-008](../crates/geo-golden/known-gaps.toml#L1643) |
| crates/geo-golden/known-gaps.toml | [cas-name-009](../crates/geo-golden/known-gaps.toml#L1651) |
| crates/geo-golden/known-gaps.toml | [cas-name-010](../crates/geo-golden/known-gaps.toml#L1659) |
| crates/geo-golden/known-gaps.toml | [cas-name-011](../crates/geo-golden/known-gaps.toml#L1666) |
| crates/geo-golden/known-gaps.toml | [cas-name-012](../crates/geo-golden/known-gaps.toml#L1673) |
| crates/geo-golden/known-gaps.toml | [cas-name-013](../crates/geo-golden/known-gaps.toml#L1681) |
| crates/geo-golden/known-gaps.toml | [cas-name-014](../crates/geo-golden/known-gaps.toml#L1689) |
| crates/geo-golden/known-gaps.toml | [cas-order-001](../crates/geo-golden/known-gaps.toml#L1696) |
| crates/geo-golden/known-gaps.toml | [cas-order-002](../crates/geo-golden/known-gaps.toml#L1704) |
| crates/geo-golden/known-gaps.toml | [cas-order-003](../crates/geo-golden/known-gaps.toml#L1711) |
| crates/geo-golden/known-gaps.toml | [cas-order-004](../crates/geo-golden/known-gaps.toml#L1719) |
| crates/geo-golden/known-gaps.toml | [cas-order-005](../crates/geo-golden/known-gaps.toml#L1727) |
| crates/geo-golden/known-gaps.toml | [cas-order-006](../crates/geo-golden/known-gaps.toml#L1735) |
| crates/geo-golden/known-gaps.toml | [cas-order-007](../crates/geo-golden/known-gaps.toml#L1743) |
| crates/geo-golden/known-gaps.toml | [cas-order-008](../crates/geo-golden/known-gaps.toml#L1751) |
| crates/geo-golden/known-gaps.toml | [cas-order-009](../crates/geo-golden/known-gaps.toml#L1759) |
| crates/geo-golden/known-gaps.toml | [cas-order-010](../crates/geo-golden/known-gaps.toml#L1767) |
| crates/geo-golden/known-gaps.toml | [cas-order-011](../crates/geo-golden/known-gaps.toml#L1775) |
| crates/geo-golden/known-gaps.toml | [cas-order-012](../crates/geo-golden/known-gaps.toml#L1783) |
| crates/geo-golden/known-gaps.toml | [cas-order-013](../crates/geo-golden/known-gaps.toml#L1791) |
| crates/geo-golden/known-gaps.toml | [cas-order-014](../crates/geo-golden/known-gaps.toml#L1799) |
| crates/geo-golden/known-gaps.toml | [cas-order-015](../crates/geo-golden/known-gaps.toml#L1807) |
| crates/geo-golden/known-gaps.toml | [cas-order-016](../crates/geo-golden/known-gaps.toml#L1815) |
| crates/geo-golden/known-gaps.toml | [cas-order-017](../crates/geo-golden/known-gaps.toml#L1823) |
| crates/geo-golden/known-gaps.toml | [cas-order-018](../crates/geo-golden/known-gaps.toml#L1831) |
| crates/geo-golden/known-gaps.toml | [cas-order-019](../crates/geo-golden/known-gaps.toml#L1839) |
| crates/geo-golden/known-gaps.toml | [cas-order-020](../crates/geo-golden/known-gaps.toml#L1847) |
| crates/geo-golden/known-gaps.toml | [cas-order-021](../crates/geo-golden/known-gaps.toml#L1855) |
| crates/geo-golden/known-gaps.toml | [cas-order-022](../crates/geo-golden/known-gaps.toml#L1863) |
| crates/geo-golden/known-gaps.toml | [cas-order-023](../crates/geo-golden/known-gaps.toml#L1871) |
| crates/geo-golden/known-gaps.toml | [cas-order-024](../crates/geo-golden/known-gaps.toml#L1879) |
| crates/geo-golden/known-gaps.toml | [cas-order-025](../crates/geo-golden/known-gaps.toml#L1887) |
| crates/geo-golden/known-gaps.toml | [cas-order-026](../crates/geo-golden/known-gaps.toml#L1895) |
| crates/geo-golden/known-gaps.toml | [cas-order-027](../crates/geo-golden/known-gaps.toml#L1903) |
| crates/geo-golden/known-gaps.toml | [cas-order-028](../crates/geo-golden/known-gaps.toml#L1911) |
| crates/geo-golden/known-gaps.toml | [cas-order-029](../crates/geo-golden/known-gaps.toml#L1919) |
| crates/geo-golden/known-gaps.toml | [cas-order-030](../crates/geo-golden/known-gaps.toml#L1927) |
| crates/geo-golden/known-gaps.toml | [cas-order-031](../crates/geo-golden/known-gaps.toml#L1935) |
| crates/geo-golden/known-gaps.toml | [cas-order-032](../crates/geo-golden/known-gaps.toml#L1943) |
| crates/geo-golden/known-gaps.toml | [cas-order-033](../crates/geo-golden/known-gaps.toml#L1951) |
| crates/geo-golden/known-gaps.toml | [cas-order-034](../crates/geo-golden/known-gaps.toml#L1959) |
| crates/geo-golden/known-gaps.toml | [cas-order-035](../crates/geo-golden/known-gaps.toml#L1967) |
| crates/geo-golden/known-gaps.toml | [cas-order-036](../crates/geo-golden/known-gaps.toml#L1975) |
| crates/geo-golden/known-gaps.toml | [cas-order-037](../crates/geo-golden/known-gaps.toml#L1983) |
| crates/geo-golden/known-gaps.toml | [cas-order-038](../crates/geo-golden/known-gaps.toml#L1991) |
| crates/geo-golden/known-gaps.toml | [cas-order-039](../crates/geo-golden/known-gaps.toml#L1998) |
| crates/geo-golden/known-gaps.toml | [cas-order-040](../crates/geo-golden/known-gaps.toml#L2005) |
| crates/geo-golden/known-gaps.toml | [cas-order-041](../crates/geo-golden/known-gaps.toml#L2012) |
| crates/geo-golden/known-gaps.toml | [cas-order-042](../crates/geo-golden/known-gaps.toml#L2019) |
| crates/geo-golden/known-gaps.toml | [cas-order-043](../crates/geo-golden/known-gaps.toml#L2026) |
| crates/geo-golden/known-gaps.toml | [cas-order-044](../crates/geo-golden/known-gaps.toml#L2033) |
| crates/geo-golden/known-gaps.toml | [cas-order-045](../crates/geo-golden/known-gaps.toml#L2040) |
| crates/geo-golden/known-gaps.toml | [cas-order-046](../crates/geo-golden/known-gaps.toml#L2047) |
| crates/geo-golden/known-gaps.toml | [cas-order-047](../crates/geo-golden/known-gaps.toml#L2054) |
| crates/geo-golden/known-gaps.toml | [cas-order-048](../crates/geo-golden/known-gaps.toml#L2061) |
| crates/geo-golden/known-gaps.toml | [cas-order-049](../crates/geo-golden/known-gaps.toml#L2068) |
| crates/geo-golden/known-gaps.toml | [cas-order-050](../crates/geo-golden/known-gaps.toml#L2075) |
| crates/geo-golden/known-gaps.toml | [cas-order-051](../crates/geo-golden/known-gaps.toml#L2082) |
| crates/geo-golden/known-gaps.toml | [cas-order-052](../crates/geo-golden/known-gaps.toml#L2089) |
| crates/geo-golden/known-gaps.toml | [cas-order-053](../crates/geo-golden/known-gaps.toml#L2096) |
| crates/geo-golden/known-gaps.toml | [cas-order-054](../crates/geo-golden/known-gaps.toml#L2103) |
| crates/geo-golden/known-gaps.toml | [cas-order-055](../crates/geo-golden/known-gaps.toml#L2110) |
| crates/geo-golden/known-gaps.toml | [cas-order-056](../crates/geo-golden/known-gaps.toml#L2117) |
| crates/geo-golden/known-gaps.toml | [cas-order-057](../crates/geo-golden/known-gaps.toml#L2124) |
| crates/geo-golden/known-gaps.toml | [cas-order-058](../crates/geo-golden/known-gaps.toml#L2131) |
| crates/geo-golden/known-gaps.toml | [cas-order-059](../crates/geo-golden/known-gaps.toml#L2138) |
| crates/geo-golden/known-gaps.toml | [cas-order-060](../crates/geo-golden/known-gaps.toml#L2145) |
| crates/geo-golden/known-gaps.toml | [cas-order-061](../crates/geo-golden/known-gaps.toml#L2152) |
| crates/geo-golden/known-gaps.toml | [cas-order-062](../crates/geo-golden/known-gaps.toml#L2159) |
| crates/geo-golden/known-gaps.toml | [cas-order-063](../crates/geo-golden/known-gaps.toml#L2166) |
| crates/geo-golden/known-gaps.toml | [cas-order-064](../crates/geo-golden/known-gaps.toml#L2173) |
| crates/geo-golden/known-gaps.toml | [cas-order-065](../crates/geo-golden/known-gaps.toml#L2180) |
| crates/geo-golden/known-gaps.toml | [cas-order-066](../crates/geo-golden/known-gaps.toml#L2187) |
| crates/geo-golden/known-gaps.toml | [cas-order-067](../crates/geo-golden/known-gaps.toml#L2194) |
| crates/geo-golden/known-gaps.toml | [cas-order-068](../crates/geo-golden/known-gaps.toml#L2201) |
| crates/geo-golden/known-gaps.toml | [cas-order-069](../crates/geo-golden/known-gaps.toml#L2208) |
| crates/geo-golden/known-gaps.toml | [cas-order-070](../crates/geo-golden/known-gaps.toml#L2215) |
| crates/geo-golden/known-gaps.toml | [cas-order-071](../crates/geo-golden/known-gaps.toml#L2222) |
| crates/geo-golden/known-gaps.toml | [cas-order-072](../crates/geo-golden/known-gaps.toml#L2229) |
| crates/geo-golden/known-gaps.toml | [cas-order-073](../crates/geo-golden/known-gaps.toml#L2236) |
| crates/geo-golden/known-gaps.toml | [cas-order-074](../crates/geo-golden/known-gaps.toml#L2243) |
| crates/geo-golden/known-gaps.toml | [cas-order-075](../crates/geo-golden/known-gaps.toml#L2250) |
| crates/geo-golden/known-gaps.toml | [cas-order-076](../crates/geo-golden/known-gaps.toml#L2257) |
| crates/geo-golden/known-gaps.toml | [cas-order-077](../crates/geo-golden/known-gaps.toml#L2265) |
| crates/geo-golden/known-gaps.toml | [cas-order-078](../crates/geo-golden/known-gaps.toml#L2273) |
| crates/geo-golden/known-gaps.toml | [cas-order-079](../crates/geo-golden/known-gaps.toml#L2281) |
| crates/geo-golden/known-gaps.toml | [cas-order-080](../crates/geo-golden/known-gaps.toml#L2289) |
| crates/geo-golden/known-gaps.toml | [cas-order-081](../crates/geo-golden/known-gaps.toml#L2297) |
| crates/geo-golden/known-gaps.toml | [cas-order-082](../crates/geo-golden/known-gaps.toml#L2305) |
| crates/geo-golden/known-gaps.toml | [cas-order-083](../crates/geo-golden/known-gaps.toml#L2313) |
| crates/geo-golden/known-gaps.toml | [cas-order-084](../crates/geo-golden/known-gaps.toml#L2321) |
| crates/geo-golden/known-gaps.toml | [cas-order-085](../crates/geo-golden/known-gaps.toml#L2329) |
| crates/geo-golden/known-gaps.toml | [cas-order-086](../crates/geo-golden/known-gaps.toml#L2337) |
| crates/geo-golden/known-gaps.toml | [cas-order-087](../crates/geo-golden/known-gaps.toml#L2345) |
| crates/geo-golden/known-gaps.toml | [cas-order-088](../crates/geo-golden/known-gaps.toml#L2353) |
| crates/geo-golden/known-gaps.toml | [cas-order-089](../crates/geo-golden/known-gaps.toml#L2361) |
| crates/geo-golden/known-gaps.toml | [cas-order-090](../crates/geo-golden/known-gaps.toml#L2369) |
| crates/geo-golden/known-gaps.toml | [cas-order-092](../crates/geo-golden/known-gaps.toml#L2377) |
| crates/geo-golden/known-gaps.toml | [cas-order-093](../crates/geo-golden/known-gaps.toml#L2384) |
| crates/geo-golden/known-gaps.toml | [cas-order-094](../crates/geo-golden/known-gaps.toml#L2392) |
| crates/geo-golden/known-gaps.toml | [cas-order-095](../crates/geo-golden/known-gaps.toml#L2400) |
| crates/geo-golden/known-gaps.toml | [cas-order-096](../crates/geo-golden/known-gaps.toml#L2408) |
| crates/geo-golden/known-gaps.toml | [cas-order-097](../crates/geo-golden/known-gaps.toml#L2416) |
| crates/geo-golden/known-gaps.toml | [cas-order-098](../crates/geo-golden/known-gaps.toml#L2424) |
| crates/geo-golden/known-gaps.toml | [cas-order-099](../crates/geo-golden/known-gaps.toml#L2431) |
| crates/geo-golden/known-gaps.toml | [cas-plot-001](../crates/geo-golden/known-gaps.toml#L2438) |
| crates/geo-golden/known-gaps.toml | [cas-plot-002](../crates/geo-golden/known-gaps.toml#L2446) |
| crates/geo-golden/known-gaps.toml | [cas-plot-003](../crates/geo-golden/known-gaps.toml#L2454) |
| crates/geo-golden/known-gaps.toml | [cas-plot-004](../crates/geo-golden/known-gaps.toml#L2462) |
| crates/geo-golden/known-gaps.toml | [cas-plot-005](../crates/geo-golden/known-gaps.toml#L2470) |
| crates/geo-golden/known-gaps.toml | [cas-plot-006](../crates/geo-golden/known-gaps.toml#L2478) |
| crates/geo-golden/known-gaps.toml | [cas-plot-007](../crates/geo-golden/known-gaps.toml#L2486) |
| crates/geo-golden/known-gaps.toml | [cas-plot-008](../crates/geo-golden/known-gaps.toml#L2494) |
| crates/geo-golden/known-gaps.toml | [cas-plot-009](../crates/geo-golden/known-gaps.toml#L2502) |
| crates/geo-golden/known-gaps.toml | [cas-plot-010](../crates/geo-golden/known-gaps.toml#L2510) |
| crates/geo-golden/known-gaps.toml | [cas-plot-011](../crates/geo-golden/known-gaps.toml#L2518) |
| crates/geo-golden/known-gaps.toml | [cas-plot-012](../crates/geo-golden/known-gaps.toml#L2526) |
| crates/geo-golden/known-gaps.toml | [cas-plot-013](../crates/geo-golden/known-gaps.toml#L2534) |
| crates/geo-golden/known-gaps.toml | [cas-plot-014](../crates/geo-golden/known-gaps.toml#L2542) |
| crates/geo-golden/known-gaps.toml | [cas-plot-015](../crates/geo-golden/known-gaps.toml#L2550) |
| crates/geo-golden/known-gaps.toml | [cas-plot-016](../crates/geo-golden/known-gaps.toml#L2558) |
| crates/geo-golden/known-gaps.toml | [cas-plot-017](../crates/geo-golden/known-gaps.toml#L2566) |
| crates/geo-golden/known-gaps.toml | [cas-plot-018](../crates/geo-golden/known-gaps.toml#L2574) |
| crates/geo-golden/known-gaps.toml | [cas-plot-019](../crates/geo-golden/known-gaps.toml#L2582) |
| crates/geo-golden/known-gaps.toml | [cas-plot-020](../crates/geo-golden/known-gaps.toml#L2590) |
| crates/geo-golden/known-gaps.toml | [cas-plot-021](../crates/geo-golden/known-gaps.toml#L2598) |
| crates/geo-golden/known-gaps.toml | [cas-plot-023](../crates/geo-golden/known-gaps.toml#L2606) |
| crates/geo-golden/known-gaps.toml | [cas-plot-024](../crates/geo-golden/known-gaps.toml#L2614) |
| crates/geo-golden/known-gaps.toml | [cas-plot-025](../crates/geo-golden/known-gaps.toml#L2622) |
| crates/geo-golden/known-gaps.toml | [cas-rows-001](../crates/geo-golden/known-gaps.toml#L2630) |
| crates/geo-golden/known-gaps.toml | [cas-rows-002](../crates/geo-golden/known-gaps.toml#L2637) |
| crates/geo-golden/known-gaps.toml | [cas-rows-003](../crates/geo-golden/known-gaps.toml#L2644) |
| crates/geo-golden/known-gaps.toml | [cas-rows-004](../crates/geo-golden/known-gaps.toml#L2651) |
| crates/geo-golden/known-gaps.toml | [cas-rows-005](../crates/geo-golden/known-gaps.toml#L2658) |
| crates/geo-golden/known-gaps.toml | [cas-rows-006](../crates/geo-golden/known-gaps.toml#L2665) |
| crates/geo-golden/known-gaps.toml | [cas-rows-007](../crates/geo-golden/known-gaps.toml#L2672) |
| crates/geo-golden/known-gaps.toml | [cas-rows-009](../crates/geo-golden/known-gaps.toml#L2679) |
| crates/geo-golden/known-gaps.toml | [cas-shape-001](../crates/geo-golden/known-gaps.toml#L2686) |
| crates/geo-golden/known-gaps.toml | [cas-shape-002](../crates/geo-golden/known-gaps.toml#L2693) |
| crates/geo-golden/known-gaps.toml | [cas-shape-003](../crates/geo-golden/known-gaps.toml#L2700) |
| crates/geo-golden/known-gaps.toml | [cas-shape-004](../crates/geo-golden/known-gaps.toml#L2707) |
| crates/geo-golden/known-gaps.toml | [cas-shape-005](../crates/geo-golden/known-gaps.toml#L2714) |
| crates/geo-golden/known-gaps.toml | [cas-shape-006](../crates/geo-golden/known-gaps.toml#L2721) |
| crates/geo-golden/known-gaps.toml | [cas-shape-007](../crates/geo-golden/known-gaps.toml#L2728) |
| crates/geo-golden/known-gaps.toml | [cas-shape-008](../crates/geo-golden/known-gaps.toml#L2736) |
| crates/geo-golden/known-gaps.toml | [cas-shape-009](../crates/geo-golden/known-gaps.toml#L2743) |
| crates/geo-golden/known-gaps.toml | [cas-shape-010](../crates/geo-golden/known-gaps.toml#L2751) |
| crates/geo-golden/known-gaps.toml | [cas-shape-011](../crates/geo-golden/known-gaps.toml#L2758) |
| crates/geo-golden/known-gaps.toml | [cas-shape-012](../crates/geo-golden/known-gaps.toml#L2765) |
| crates/geo-golden/known-gaps.toml | [cas-shape-013](../crates/geo-golden/known-gaps.toml#L2772) |
| crates/geo-golden/known-gaps.toml | [cas-shape-014](../crates/geo-golden/known-gaps.toml#L2780) |
| crates/geo-golden/known-gaps.toml | [cas-shape-015](../crates/geo-golden/known-gaps.toml#L2788) |
| crates/geo-golden/known-gaps.toml | [cas-shape-016](../crates/geo-golden/known-gaps.toml#L2796) |
| crates/geo-golden/known-gaps.toml | [cas-shape-017](../crates/geo-golden/known-gaps.toml#L2803) |
| crates/geo-golden/known-gaps.toml | [cas-shape-018](../crates/geo-golden/known-gaps.toml#L2810) |
| crates/geo-golden/known-gaps.toml | [cas-shape-019](../crates/geo-golden/known-gaps.toml#L2817) |
| crates/geo-golden/known-gaps.toml | [cas-shape-021](../crates/geo-golden/known-gaps.toml#L2824) |
| crates/geo-golden/known-gaps.toml | [cas-shape-023](../crates/geo-golden/known-gaps.toml#L2832) |
| crates/geo-golden/known-gaps.toml | [cas-shape-024](../crates/geo-golden/known-gaps.toml#L2839) |
| crates/geo-golden/known-gaps.toml | [cas-shape-025](../crates/geo-golden/known-gaps.toml#L2847) |
| crates/geo-golden/known-gaps.toml | [cas-shape-026](../crates/geo-golden/known-gaps.toml#L2854) |
| crates/geo-golden/known-gaps.toml | [cas-shape-028](../crates/geo-golden/known-gaps.toml#L2862) |
| crates/geo-golden/known-gaps.toml | [cas-shape-029](../crates/geo-golden/known-gaps.toml#L2869) |
| crates/geo-golden/known-gaps.toml | [cas-shape-030](../crates/geo-golden/known-gaps.toml#L2876) |
| crates/geo-golden/known-gaps.toml | [cas-shape-031](../crates/geo-golden/known-gaps.toml#L2883) |
| crates/geo-golden/known-gaps.toml | [cas-shape-032](../crates/geo-golden/known-gaps.toml#L2890) |
| crates/geo-golden/known-gaps.toml | [cas-shape-033](../crates/geo-golden/known-gaps.toml#L2897) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-007](../crates/geo-golden/known-gaps.toml#L2904) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-008](../crates/geo-golden/known-gaps.toml#L2912) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-009](../crates/geo-golden/known-gaps.toml#L2920) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-010](../crates/geo-golden/known-gaps.toml#L2928) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-011](../crates/geo-golden/known-gaps.toml#L2936) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-012](../crates/geo-golden/known-gaps.toml#L2944) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-013](../crates/geo-golden/known-gaps.toml#L2952) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-014](../crates/geo-golden/known-gaps.toml#L2960) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-015](../crates/geo-golden/known-gaps.toml#L2968) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-016](../crates/geo-golden/known-gaps.toml#L2976) |
| crates/geo-golden/known-gaps.toml | [cas-simplify-017](../crates/geo-golden/known-gaps.toml#L2984) |
| crates/geo-golden/known-gaps.toml | [cas-solve-013](../crates/geo-golden/known-gaps.toml#L2992) |
| crates/geo-golden/known-gaps.toml | [cas-solve-040](../crates/geo-golden/known-gaps.toml#L2999) |
| crates/geo-golden/known-gaps.toml | [cas-solve-041](../crates/geo-golden/known-gaps.toml#L3006) |
| crates/geo-golden/known-gaps.toml | [cas-solve-045](../crates/geo-golden/known-gaps.toml#L3013) |
| crates/geo-golden/known-gaps.toml | [cas-start-001](../crates/geo-golden/known-gaps.toml#L3020) |
| crates/geo-golden/known-gaps.toml | [cas-start-002](../crates/geo-golden/known-gaps.toml#L3028) |
| crates/geo-golden/known-gaps.toml | [cas-start-003](../crates/geo-golden/known-gaps.toml#L3036) |
| crates/geo-golden/known-gaps.toml | [cas-start-004](../crates/geo-golden/known-gaps.toml#L3044) |
| crates/geo-golden/known-gaps.toml | [cas-start-005](../crates/geo-golden/known-gaps.toml#L3052) |
| crates/geo-golden/known-gaps.toml | [cas-start-006](../crates/geo-golden/known-gaps.toml#L3060) |
| crates/geo-golden/known-gaps.toml | [cas-start-007](../crates/geo-golden/known-gaps.toml#L3068) |
| crates/geo-golden/known-gaps.toml | [cas-start-008](../crates/geo-golden/known-gaps.toml#L3076) |
| crates/geo-golden/known-gaps.toml | [cas-start-009](../crates/geo-golden/known-gaps.toml#L3084) |
| crates/geo-golden/known-gaps.toml | [cas-start-010](../crates/geo-golden/known-gaps.toml#L3092) |
| crates/geo-golden/known-gaps.toml | [cas-start-011](../crates/geo-golden/known-gaps.toml#L3100) |
| crates/geo-golden/known-gaps.toml | [cas-start-012](../crates/geo-golden/known-gaps.toml#L3108) |
| crates/geo-golden/known-gaps.toml | [cas-start-013](../crates/geo-golden/known-gaps.toml#L3116) |
| crates/geo-golden/known-gaps.toml | [cas-start-014](../crates/geo-golden/known-gaps.toml#L3124) |
| crates/geo-golden/known-gaps.toml | [cas-start-015](../crates/geo-golden/known-gaps.toml#L3132) |
| crates/geo-golden/known-gaps.toml | [cas-start-016](../crates/geo-golden/known-gaps.toml#L3140) |
| crates/geo-golden/known-gaps.toml | [cas-start-017](../crates/geo-golden/known-gaps.toml#L3148) |
| crates/geo-golden/known-gaps.toml | [cas-start-018](../crates/geo-golden/known-gaps.toml#L3156) |
| crates/geo-golden/known-gaps.toml | [cas-start-019](../crates/geo-golden/known-gaps.toml#L3164) |
| crates/geo-golden/known-gaps.toml | [cas-start-020](../crates/geo-golden/known-gaps.toml#L3172) |
| crates/geo-golden/known-gaps.toml | [cas-start-021](../crates/geo-golden/known-gaps.toml#L3180) |
| crates/geo-golden/known-gaps.toml | [cas-start-022](../crates/geo-golden/known-gaps.toml#L3188) |
| crates/geo-golden/known-gaps.toml | [cas-start-023](../crates/geo-golden/known-gaps.toml#L3196) |
| crates/geo-golden/known-gaps.toml | [cas-start-024](../crates/geo-golden/known-gaps.toml#L3204) |
| crates/geo-golden/known-gaps.toml | [cas-start-025](../crates/geo-golden/known-gaps.toml#L3212) |
| crates/geo-golden/known-gaps.toml | [cas-start-026](../crates/geo-golden/known-gaps.toml#L3220) |
| crates/geo-golden/known-gaps.toml | [curvepairs-bounded-001](../crates/geo-golden/known-gaps.toml#L3230) |
| crates/geo-golden/known-gaps.toml | [curvepairs-coincident-001](../crates/geo-golden/known-gaps.toml#L3238) |
| crates/geo-golden/known-gaps.toml | [curvepairs-coincident-002](../crates/geo-golden/known-gaps.toml#L3246) |
| crates/geo-golden/known-gaps.toml | [curvepairs-growth-001](../crates/geo-golden/known-gaps.toml#L3254) |
| crates/geo-golden/known-gaps.toml | [curvepairs-independent-001](../crates/geo-golden/known-gaps.toml#L3262) |
| crates/geo-golden/known-gaps.toml | [curvepairs-order-001](../crates/geo-golden/known-gaps.toml#L3270) |
| crates/geo-golden/known-gaps.toml | [curvepairs-parabola-001](../crates/geo-golden/known-gaps.toml#L3278) |
| crates/geo-golden/known-gaps.toml | [curvepairs-parabola-002](../crates/geo-golden/known-gaps.toml#L3286) |
| crates/geo-golden/known-gaps.toml | [curvepairs-radical-001](../crates/geo-golden/known-gaps.toml#L3294) |
| crates/geo-golden/known-gaps.toml | [curvepairs-radical-002](../crates/geo-golden/known-gaps.toml#L3302) |
| crates/geo-golden/known-gaps.toml | [curvepairs-radical-003](../crates/geo-golden/known-gaps.toml#L3310) |
| crates/geo-golden/known-gaps.toml | [curvepairs-radical-004](../crates/geo-golden/known-gaps.toml#L3318) |
| crates/geo-golden/known-gaps.toml | [curvepairs-radical-005](../crates/geo-golden/known-gaps.toml#L3326) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-cas-001](../crates/geo-golden/known-gaps.toml#L3336) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-cas-002](../crates/geo-golden/known-gaps.toml#L3344) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-cas-003](../crates/geo-golden/known-gaps.toml#L3352) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-cas-004](../crates/geo-golden/known-gaps.toml#L3360) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-cas-005](../crates/geo-golden/known-gaps.toml#L3368) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-cas-006](../crates/geo-golden/known-gaps.toml#L3376) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-001](../crates/geo-golden/known-gaps.toml#L3384) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-002](../crates/geo-golden/known-gaps.toml#L3392) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-003](../crates/geo-golden/known-gaps.toml#L3400) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-004](../crates/geo-golden/known-gaps.toml#L3408) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-005](../crates/geo-golden/known-gaps.toml#L3416) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-006](../crates/geo-golden/known-gaps.toml#L3424) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-007](../crates/geo-golden/known-gaps.toml#L3432) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-008](../crates/geo-golden/known-gaps.toml#L3440) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-009](../crates/geo-golden/known-gaps.toml#L3448) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-010](../crates/geo-golden/known-gaps.toml#L3456) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-polynomial-011](../crates/geo-golden/known-gaps.toml#L3464) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-001](../crates/geo-golden/known-gaps.toml#L3472) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-002](../crates/geo-golden/known-gaps.toml#L3480) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-003](../crates/geo-golden/known-gaps.toml#L3487) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-004](../crates/geo-golden/known-gaps.toml#L3495) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-005](../crates/geo-golden/known-gaps.toml#L3503) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-006](../crates/geo-golden/known-gaps.toml#L3511) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-007](../crates/geo-golden/known-gaps.toml#L3519) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-008](../crates/geo-golden/known-gaps.toml#L3526) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-009](../crates/geo-golden/known-gaps.toml#L3533) |
| crates/geo-golden/known-gaps.toml | [odesymbolic-constant-010](../crates/geo-golden/known-gaps.toml#L3540) |
| crates/geo-golden/known-gaps.toml | [cas-literal-001](../crates/geo-golden/known-gaps.toml#L3567) |
| crates/geo-golden/known-gaps.toml | [cas-assume-001](../crates/geo-golden/known-gaps.toml#L3586) |
| crates/geo-golden/known-gaps.toml | [cas-assume-002](../crates/geo-golden/known-gaps.toml#L3593) |
| crates/geo-golden/known-gaps.toml | [cas-cfactor-001](../crates/geo-golden/known-gaps.toml#L3600) |
| crates/geo-golden/known-gaps.toml | [cas-cfactor-002](../crates/geo-golden/known-gaps.toml#L3607) |
| crates/geo-golden/known-gaps.toml | [cas-cfactor-003](../crates/geo-golden/known-gaps.toml#L3614) |
| crates/geo-golden/known-gaps.toml | [cas-cifactor-001](../crates/geo-golden/known-gaps.toml#L3621) |
| crates/geo-golden/known-gaps.toml | [cas-cifactor-002](../crates/geo-golden/known-gaps.toml#L3628) |
| crates/geo-golden/known-gaps.toml | [cas-cifactor-003](../crates/geo-golden/known-gaps.toml#L3635) |
| crates/geo-golden/known-gaps.toml | [cas-integralsymbolic-001](../crates/geo-golden/known-gaps.toml#L3642) |
| crates/geo-golden/known-gaps.toml | [cas-integralsymbolic-002](../crates/geo-golden/known-gaps.toml#L3649) |
| crates/geo-golden/known-gaps.toml | [cas-integralsymbolic-003](../crates/geo-golden/known-gaps.toml#L3656) |
| crates/geo-golden/known-gaps.toml | [cas-eliminate-001](../crates/geo-golden/known-gaps.toml#L3663) |
| crates/geo-golden/known-gaps.toml | [cas-eliminate-002](../crates/geo-golden/known-gaps.toml#L3670) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerlex-001](../crates/geo-golden/known-gaps.toml#L3677) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerlex-002](../crates/geo-golden/known-gaps.toml#L3684) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerlex-003](../crates/geo-golden/known-gaps.toml#L3691) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerdegrevlex-001](../crates/geo-golden/known-gaps.toml#L3698) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerdegrevlex-002](../crates/geo-golden/known-gaps.toml#L3705) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerdegrevlex-003](../crates/geo-golden/known-gaps.toml#L3712) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerlexdeg-001](../crates/geo-golden/known-gaps.toml#L3719) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerlexdeg-002](../crates/geo-golden/known-gaps.toml#L3726) |
| crates/geo-golden/known-gaps.toml | [cas-groebnerlexdeg-003](../crates/geo-golden/known-gaps.toml#L3733) |
| crates/geo-golden/known-gaps.toml | [cas-numeric-001](../crates/geo-golden/known-gaps.toml#L3740) |
| crates/geo-golden/known-gaps.toml | [cas-numeric-002](../crates/geo-golden/known-gaps.toml#L3747) |
| crates/geo-golden/known-gaps.toml | [cas-numeric-003](../crates/geo-golden/known-gaps.toml#L3754) |
| crates/geo-golden/known-gaps.toml | [cas-mixednumber-001](../crates/geo-golden/known-gaps.toml#L3761) |
| crates/geo-golden/known-gaps.toml | [cas-mixednumber-002](../crates/geo-golden/known-gaps.toml#L3768) |
| crates/geo-golden/known-gaps.toml | [cas-rationalize-001](../crates/geo-golden/known-gaps.toml#L3775) |
| crates/geo-golden/known-gaps.toml | [cas-rationalize-002](../crates/geo-golden/known-gaps.toml#L3782) |
| crates/geo-golden/known-gaps.toml | [cas-solvecubic-001](../crates/geo-golden/known-gaps.toml#L3789) |
| crates/geo-golden/known-gaps.toml | [cas-solvecubic-002](../crates/geo-golden/known-gaps.toml#L3796) |
| crates/geo-golden/known-gaps.toml | [cas-solvecubic-003](../crates/geo-golden/known-gaps.toml#L3803) |
| crates/geo-golden/known-gaps.toml | [cas-solvequartic-001](../crates/geo-golden/known-gaps.toml#L3810) |
| crates/geo-golden/known-gaps.toml | [cas-solvequartic-002](../crates/geo-golden/known-gaps.toml#L3817) |
| crates/geo-golden/known-gaps.toml | [cas-jordandiagonalization-001](../crates/geo-golden/known-gaps.toml#L3824) |
| crates/geo-golden/known-gaps.toml | [cas-jordandiagonalization-002](../crates/geo-golden/known-gaps.toml#L3831) |
| crates/geo-golden/known-gaps.toml | [cas-eigenvectors-001](../crates/geo-golden/known-gaps.toml#L3838) |
| crates/geo-golden/known-gaps.toml | [cas-eigenvectors-002](../crates/geo-golden/known-gaps.toml#L3845) |
| crates/geo-golden/known-gaps.toml | [cas-eigenvalues-001](../crates/geo-golden/known-gaps.toml#L3852) |
| crates/geo-golden/known-gaps.toml | [cas-eigenvalues-002](../crates/geo-golden/known-gaps.toml#L3859) |
| crates/geo-golden/known-gaps.toml | [cas-laplace-001](../crates/geo-golden/known-gaps.toml#L3866) |
| crates/geo-golden/known-gaps.toml | [cas-laplace-002](../crates/geo-golden/known-gaps.toml#L3873) |
| crates/geo-golden/known-gaps.toml | [cas-laplace-003](../crates/geo-golden/known-gaps.toml#L3880) |
| crates/geo-golden/known-gaps.toml | [cas-laplace-004](../crates/geo-golden/known-gaps.toml#L3887) |
| crates/geo-golden/known-gaps.toml | [cas-inverselaplace-001](../crates/geo-golden/known-gaps.toml#L3894) |
| crates/geo-golden/known-gaps.toml | [cas-inverselaplace-002](../crates/geo-golden/known-gaps.toml#L3901) |
| crates/geo-golden/known-gaps.toml | [cas-inverselaplace-003](../crates/geo-golden/known-gaps.toml#L3908) |
| crates/geo-golden/known-gaps.toml | [cas-inverselaplace-004](../crates/geo-golden/known-gaps.toml#L3915) |
| crates/geo-golden/known-gaps.toml | [cas-substitute-001](../crates/geo-golden/known-gaps.toml#L3922) |
| crates/geo-golden/known-gaps.toml | [cas-substitute-002](../crates/geo-golden/known-gaps.toml#L3929) |
| crates/geo-golden/known-gaps.toml | [cas-substitute-003](../crates/geo-golden/known-gaps.toml#L3936) |
| crates/geo-golden/known-gaps.toml | [cas-substitute-004](../crates/geo-golden/known-gaps.toml#L3943) |
| crates/geo-golden/known-gaps.toml | [cas-substitute-005](../crates/geo-golden/known-gaps.toml#L3950) |
| crates/geo-golden/known-gaps.toml | [cas-toexponential-001](../crates/geo-golden/known-gaps.toml#L3957) |
| crates/geo-golden/known-gaps.toml | [cas-toexponential-002](../crates/geo-golden/known-gaps.toml#L3964) |
| crates/geo-golden/known-gaps.toml | [cas-extendedgcd-001](../crates/geo-golden/known-gaps.toml#L3971) |
| crates/geo-golden/known-gaps.toml | [cas-extendedgcd-002](../crates/geo-golden/known-gaps.toml#L3978) |
| crates/geo-golden/known-gaps.toml | [cas-extendedgcd-003](../crates/geo-golden/known-gaps.toml#L3985) |
| crates/geo-golden/known-gaps.toml | [cas-modularexponent-001](../crates/geo-golden/known-gaps.toml#L3992) |
| crates/geo-golden/known-gaps.toml | [cas-modularexponent-002](../crates/geo-golden/known-gaps.toml#L3999) |
| crates/geo-golden/known-gaps.toml | [cas-characteristicpolynomial-001](../crates/geo-golden/known-gaps.toml#L4006) |
| crates/geo-golden/known-gaps.toml | [cas-characteristicpolynomial-002](../crates/geo-golden/known-gaps.toml#L4013) |
| crates/geo-golden/known-gaps.toml | [cas-minimalpolynomial-001](../crates/geo-golden/known-gaps.toml#L4020) |
| crates/geo-golden/known-gaps.toml | [cas-minimalpolynomial-002](../crates/geo-golden/known-gaps.toml#L4027) |
| crates/geo-golden/known-gaps.toml | [cas-ludecomposition-001](../crates/geo-golden/known-gaps.toml#L4034) |
| crates/geo-golden/known-gaps.toml | [cas-ludecomposition-002](../crates/geo-golden/known-gaps.toml#L4041) |
| crates/geo-golden/known-gaps.toml | [cas-qrdecomposition-001](../crates/geo-golden/known-gaps.toml#L4048) |
| crates/geo-golden/known-gaps.toml | [cas-qrdecomposition-002](../crates/geo-golden/known-gaps.toml#L4055) |
| crates/geo-golden/known-gaps.toml | [cascell-closing-004](../crates/geo-golden/known-gaps.toml#L4062) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-001](../crates/geo-golden/known-gaps.toml#L4069) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-002](../crates/geo-golden/known-gaps.toml#L4076) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-003](../crates/geo-golden/known-gaps.toml#L4083) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-004](../crates/geo-golden/known-gaps.toml#L4090) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-005](../crates/geo-golden/known-gaps.toml#L4097) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-006](../crates/geo-golden/known-gaps.toml#L4104) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-007](../crates/geo-golden/known-gaps.toml#L4111) |
| crates/geo-golden/known-gaps.toml | [cascell-stackclose-008](../crates/geo-golden/known-gaps.toml#L4118) |
| crates/geo-golden/known-gaps.toml | [casview-closing-001](../crates/geo-golden/known-gaps.toml#L4125) |
| crates/geo-golden/known-gaps.toml | [casview-closing-007](../crates/geo-golden/known-gaps.toml#L4132) |
| crates/geo-golden/known-gaps.toml | [casview-closing-008](../crates/geo-golden/known-gaps.toml#L4139) |
| crates/geo-golden/known-gaps.toml | [casview-closing-009](../crates/geo-golden/known-gaps.toml#L4146) |
| crates/geo-golden/known-gaps.toml | [cascell-lastround-006](../crates/geo-golden/known-gaps.toml#L4153) |
| crates/geo-golden/known-gaps.toml | [cascell-lastcommands-001](../crates/geo-golden/known-gaps.toml#L4160) |
| crates/geo-golden/known-gaps.toml | [setops-cas-001](../crates/geo-golden/known-gaps.toml#L4174) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1244](../crates/geo-golden/t-pairs-gaps.toml#L153) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1281](../crates/geo-golden/t-pairs-gaps.toml#L161) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1643](../crates/geo-golden/t-pairs-gaps.toml#L233) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1649](../crates/geo-golden/t-pairs-gaps.toml#L241) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2059](../crates/geo-golden/t-pairs-gaps.toml#L513) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:105](../crates/geo-golden/t-pairs-gaps.toml#L1839) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:111](../crates/geo-golden/t-pairs-gaps.toml#L1847) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:117](../crates/geo-golden/t-pairs-gaps.toml#L1855) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:130](../crates/geo-golden/t-pairs-gaps.toml#L1863) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:136](../crates/geo-golden/t-pairs-gaps.toml#L1871) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:142](../crates/geo-golden/t-pairs-gaps.toml#L1879) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:148](../crates/geo-golden/t-pairs-gaps.toml#L1887) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:154](../crates/geo-golden/t-pairs-gaps.toml#L1895) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:160](../crates/geo-golden/t-pairs-gaps.toml#L1903) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:166](../crates/geo-golden/t-pairs-gaps.toml#L1911) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:172](../crates/geo-golden/t-pairs-gaps.toml#L1919) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:178](../crates/geo-golden/t-pairs-gaps.toml#L1927) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:187](../crates/geo-golden/t-pairs-gaps.toml#L1935) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:188](../crates/geo-golden/t-pairs-gaps.toml#L1943) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:194](../crates/geo-golden/t-pairs-gaps.toml#L1951) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:200](../crates/geo-golden/t-pairs-gaps.toml#L1959) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:201](../crates/geo-golden/t-pairs-gaps.toml#L1967) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:206](../crates/geo-golden/t-pairs-gaps.toml#L1975) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:211](../crates/geo-golden/t-pairs-gaps.toml#L1983) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:216](../crates/geo-golden/t-pairs-gaps.toml#L1991) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:222](../crates/geo-golden/t-pairs-gaps.toml#L1999) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:223](../crates/geo-golden/t-pairs-gaps.toml#L2007) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:224](../crates/geo-golden/t-pairs-gaps.toml#L2015) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:230](../crates/geo-golden/t-pairs-gaps.toml#L2023) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:63](../crates/geo-golden/t-pairs-gaps.toml#L2031) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:69](../crates/geo-golden/t-pairs-gaps.toml#L2039) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:75](../crates/geo-golden/t-pairs-gaps.toml#L2047) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsUsingMockedCasTest.java:99](../crates/geo-golden/t-pairs-gaps.toml#L2055) |
| crates/geo-golden/known-gaps-giac.toml | [cascell-stackclose-007](../crates/geo-golden/known-gaps-giac.toml#L1969) |
| crates/geo-golden/t-pairs-gaps-giac.toml | [commands/CommandsTest.java:4238](../crates/geo-golden/t-pairs-gaps-giac.toml#L11) |
| crates/geo-golden/t-pairs-gaps-giac.toml | [commands/CommandsTest.java:4239](../crates/geo-golden/t-pairs-gaps-giac.toml#L19) |
| crates/geo-golden/t-pairs-gaps-giac.toml | [commands/CommandsUsingMockedCasTest.java:178](../crates/geo-golden/t-pairs-gaps-giac.toml#L27) |

## Step 5. 3D, OFF, 3D animation and scripts

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [Line operators (`∥`, `⟂`, `⊗`) with 3D operands](../DIFFERENCES.md?plain=1#L23) |
| DIFFERENCES.md (prose) | [3D view commands of scripts](../DIFFERENCES.md?plain=1#L40) |
| DIFFERENCES.md (prose) | [`ClosestPointRegion(region, point)`, `ClosestPointRegion(point, region)`](../DIFFERENCES.md?plain=1#L125) |
| DIFFERENCES.md (prose) | [`SurdText(point)` with 3D coordinates](../DIFFERENCES.md?plain=1#L206) |
| DIFFERENCES.md (prose) | [3D lines and surfaces](../DIFFERENCES.md?plain=1#L213) |
| DIFFERENCES.md (prose) | [Other definition attributes](../DIFFERENCES.md?plain=1#L356) |
| DIFFERENCES.md (prose) | [Views](../DIFFERENCES.md?plain=1#L357) |
| DIFFERENCES.md (prose) | [Sidebar 3D Graphics perspective](../DIFFERENCES.md?plain=1#L450) |
| DIFFERENCES.md (prose) | [Unknown 3D tools](../DIFFERENCES.md?plain=1#L477) |
| DIFFERENCES.md (prose) | [Ctrl+Shift+3](../DIFFERENCES.md?plain=1#L506) |
| DIFFERENCES.md (prose) | [Open `.off`](../DIFFERENCES.md?plain=1#L518) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2834](../DIFFERENCES.md?plain=1#L650) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4030 (+1)](../DIFFERENCES.md?plain=1#L651) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3892](../DIFFERENCES.md?plain=1#L652) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4093 (+1)](../DIFFERENCES.md?plain=1#L653) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3986](../DIFFERENCES.md?plain=1#L654) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3912 (+2)](../DIFFERENCES.md?plain=1#L655) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:178](../DIFFERENCES.md?plain=1#L663) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4046](../DIFFERENCES.md?plain=1#L664) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4048](../DIFFERENCES.md?plain=1#L665) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:187](../DIFFERENCES.md?plain=1#L667) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:175](../DIFFERENCES.md?plain=1#L668) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4045 (+1)](../DIFFERENCES.md?plain=1#L669) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:538](../DIFFERENCES.md?plain=1#L670) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:548](../DIFFERENCES.md?plain=1#L671) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4025 (+3)](../DIFFERENCES.md?plain=1#L672) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4072 (+1)](../DIFFERENCES.md?plain=1#L673) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:184](../DIFFERENCES.md?plain=1#L680) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:190](../DIFFERENCES.md?plain=1#L681) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3147](../DIFFERENCES.md?plain=1#L682) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:183](../DIFFERENCES.md?plain=1#L683) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:188 (+1)](../DIFFERENCES.md?plain=1#L684) |
| DIFFERENCES.md (Verified t-pairs gap families) | [arithmetic/ArithmeticTest.java:739 (+4)](../DIFFERENCES.md?plain=1#L685) |
| DIFFERENCES.md (Verified t-pairs gap families) | [arithmetic/ArithmeticTest.java:339](../DIFFERENCES.md?plain=1#L696) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1029 (+2)](../DIFFERENCES.md?plain=1#L697) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3363](../DIFFERENCES.md?plain=1#L698) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1183](../DIFFERENCES.md?plain=1#L699) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CmdImplicitSurfaceTest.java:38](../DIFFERENCES.md?plain=1#L700) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsIn2DAppTest.java:45](../DIFFERENCES.md?plain=1#L701) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1038 (+2)](../DIFFERENCES.md?plain=1#L702) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1378 (+1)](../DIFFERENCES.md?plain=1#L703) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1380](../DIFFERENCES.md?plain=1#L704) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1531 (+1)](../DIFFERENCES.md?plain=1#L705) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1580](../DIFFERENCES.md?plain=1#L706) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1928 (+1)](../DIFFERENCES.md?plain=1#L712) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2214 (+1)](../DIFFERENCES.md?plain=1#L713) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2814](../DIFFERENCES.md?plain=1#L722) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2822](../DIFFERENCES.md?plain=1#L723) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2795](../DIFFERENCES.md?plain=1#L724) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2881 (+1)](../DIFFERENCES.md?plain=1#L725) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3118 (+1)](../DIFFERENCES.md?plain=1#L726) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3119](../DIFFERENCES.md?plain=1#L727) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3122 (+2)](../DIFFERENCES.md?plain=1#L728) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3137 (+1)](../DIFFERENCES.md?plain=1#L729) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3213 (+6)](../DIFFERENCES.md?plain=1#L730) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3224 (+1)](../DIFFERENCES.md?plain=1#L731) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3282 (+1)](../DIFFERENCES.md?plain=1#L732) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4352](../DIFFERENCES.md?plain=1#L739) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4369 (+4)](../DIFFERENCES.md?plain=1#L741) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4555](../DIFFERENCES.md?plain=1#L744) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4752](../DIFFERENCES.md?plain=1#L748) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:815](../DIFFERENCES.md?plain=1#L760) |
| DIFFERENCES.md (Verified t-pairs gap families) | [arithmetic/ArithmeticTest.java:337](../DIFFERENCES.md?plain=1#L764) |
| DIFFERENCES.md (Verified t-pairs gap families) | [arithmetic/ArithmeticTest.java:338](../DIFFERENCES.md?plain=1#L765) |
| DIFFERENCES.md (Verified t-pairs gap families) | [arithmetic/ArithmeticTest.java:489](../DIFFERENCES.md?plain=1#L766) |
| DIFFERENCES.md (Verified t-pairs gap families) | [arithmetic/ArithmeticTest.java:779](../DIFFERENCES.md?plain=1#L767) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1376](../DIFFERENCES.md?plain=1#L769) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2583](../DIFFERENCES.md?plain=1#L771) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2810](../DIFFERENCES.md?plain=1#L772) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2816](../DIFFERENCES.md?plain=1#L773) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2818](../DIFFERENCES.md?plain=1#L774) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2836](../DIFFERENCES.md?plain=1#L775) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3132](../DIFFERENCES.md?plain=1#L776) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:3662](../DIFFERENCES.md?plain=1#L777) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4024 (+1)](../DIFFERENCES.md?plain=1#L778) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4042](../DIFFERENCES.md?plain=1#L779) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:417](../DIFFERENCES.md?plain=1#L780) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2828 (+4)](../DIFFERENCES.md?plain=1#L781) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:907 (+1)](../DIFFERENCES.md?plain=1#L782) |
| DIFFERENCES.md (Verified t-pairs gap families) | [arithmetic/ArithmeticTest.java:226](../DIFFERENCES.md?plain=1#L783) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2228](../DIFFERENCES.md?plain=1#L784) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2832](../DIFFERENCES.md?plain=1#L785) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2267](../DIFFERENCES.md?plain=1#L786) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2827 (+4)](../DIFFERENCES.md?plain=1#L787) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4742](../DIFFERENCES.md?plain=1#L788) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4751](../DIFFERENCES.md?plain=1#L789) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4753](../DIFFERENCES.md?plain=1#L790) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4665](../DIFFERENCES.md?plain=1#L791) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:684](../DIFFERENCES.md?plain=1#L793) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:1548](../DIFFERENCES.md?plain=1#L794) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2603 (+5)](../DIFFERENCES.md?plain=1#L795) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2483 (+4)](../DIFFERENCES.md?plain=1#L797) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4872](../DIFFERENCES.md?plain=1#L798) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4769](../DIFFERENCES.md?plain=1#L802) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:681](../DIFFERENCES.md?plain=1#L803) |
| DIFFERENCES.md (Verified t-pairs gap families) | [kernelND/GeoSurfaceCartesian3DTest.java:55](../DIFFERENCES.md?plain=1#L804) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2223](../DIFFERENCES.md?plain=1#L805) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:2224](../DIFFERENCES.md?plain=1#L806) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:419 (+3)](../DIFFERENCES.md?plain=1#L807) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:418](../DIFFERENCES.md?plain=1#L808) |
| docs/command-matrix.csv | [Volume](command-matrix.csv#L84) |
| docs/command-matrix.csv | [ImplicitSurface](command-matrix.csv#L153) |
| docs/command-matrix.csv | [Side](command-matrix.csv#L465) |
| docs/command-matrix.csv | [Bottom](command-matrix.csv#L470) |
| docs/command-matrix.csv | [Cone](command-matrix.csv#L471) |
| docs/command-matrix.csv | [Cube](command-matrix.csv#L472) |
| docs/command-matrix.csv | [Cylinder](command-matrix.csv#L473) |
| docs/command-matrix.csv | [Dodecahedron](command-matrix.csv#L474) |
| docs/command-matrix.csv | [Ends](command-matrix.csv#L475) |
| docs/command-matrix.csv | [Icosahedron](command-matrix.csv#L476) |
| docs/command-matrix.csv | [Octahedron](command-matrix.csv#L477) |
| docs/command-matrix.csv | [Plane](command-matrix.csv#L478) |
| docs/command-matrix.csv | [QuadricSide](command-matrix.csv#L479) |
| docs/command-matrix.csv | [Surface](command-matrix.csv#L480) |
| docs/command-matrix.csv | [Tetrahedron](command-matrix.csv#L481) |
| docs/command-matrix.csv | [Top](command-matrix.csv#L482) |
| docs/command-matrix.csv | [Sphere](command-matrix.csv#L483) |
| docs/command-matrix.csv | [Prism](command-matrix.csv#L484) |
| docs/command-matrix.csv | [Pyramid](command-matrix.csv#L485) |
| docs/command-matrix.csv | [PlaneBisector](command-matrix.csv#L486) |
| docs/command-matrix.csv | [OrthogonalPlane](command-matrix.csv#L488) |
| docs/command-matrix.csv | [PerpendicularPlane](command-matrix.csv#L489) |
| docs/command-matrix.csv | [ConeInfinite](command-matrix.csv#L490) |
| docs/command-matrix.csv | [InfiniteCone](command-matrix.csv#L491) |
| docs/command-matrix.csv | [CylinderInfinite](command-matrix.csv#L492) |
| docs/command-matrix.csv | [InfiniteCylinder](command-matrix.csv#L493) |
| docs/command-matrix.csv | [IntersectCircle](command-matrix.csv#L494) |
| docs/command-matrix.csv | [IntersectConic](command-matrix.csv#L495) |
| docs/command-matrix.csv | [Height](command-matrix.csv#L496) |
| docs/command-matrix.csv | [CornerThreeD](command-matrix.csv#L497) |
| docs/command-matrix.csv | [Net](command-matrix.csv#L498) |
| docs/command-matrix.csv | [Polyhedron](command-matrix.csv#L508) |
| docs/script-commands.csv | [SetLevelOfDetail / 1](script-commands.csv#L27) |
| docs/script-commands.csv | [SetCoords / 2b (3D objects)](script-commands.csv#L55) |
| docs/script-commands.csv | [Pan / 2 (undocumented)](script-commands.csv#L68) |
| docs/script-commands.csv | [ZoomIn / 5](script-commands.csv#L73) |
| docs/script-commands.csv | [SetActiveView / 3 (undocumented)](script-commands.csv#L78) |
| docs/script-commands.csv | [SetAxesRatio / 2 (undocumented)](script-commands.csv#L80) |
| docs/script-commands.csv | [SetViewDirection / 1](script-commands.csv#L87) |
| docs/script-commands.csv | [SetViewDirection / 2a](script-commands.csv#L88) |
| docs/script-commands.csv | [SetViewDirection / 2b](script-commands.csv#L89) |
| docs/script-commands.csv | [SetViewDirection / 2c](script-commands.csv#L90) |
| docs/script-commands.csv | [SetViewDirection / 2d (undocumented)](script-commands.csv#L91) |
| docs/script-commands.csv | [SetViewDirection / 3](script-commands.csv#L92) |
| docs/script-commands.csv | [SetSpinSpeed / 1](script-commands.csv#L93) |
| docs/mode-matrix.csv | [MODE_INTERSECTION_CURVE / 69](mode-matrix.csv#L69) |
| docs/mode-matrix.csv | [MODE_VIEW_IN_FRONT_OF / 502](mode-matrix.csv#L82) |
| docs/mode-matrix.csv | [MODE_PLANE_THREE_POINTS / 510](mode-matrix.csv#L83) |
| docs/mode-matrix.csv | [MODE_PLANE / 511](mode-matrix.csv#L84) |
| docs/mode-matrix.csv | [MODE_ORTHOGONAL_PLANE / 512](mode-matrix.csv#L85) |
| docs/mode-matrix.csv | [MODE_PARALLEL_PLANE / 513](mode-matrix.csv#L86) |
| docs/mode-matrix.csv | [MODE_ORTHOGONAL_THREE_D / 514](mode-matrix.csv#L87) |
| docs/mode-matrix.csv | [MODE_SPHERE_POINT_RADIUS / 520](mode-matrix.csv#L88) |
| docs/mode-matrix.csv | [MODE_SPHERE_TWO_POINTS / 521](mode-matrix.csv#L89) |
| docs/mode-matrix.csv | [MODE_CONE_TWO_POINTS_RADIUS / 522](mode-matrix.csv#L90) |
| docs/mode-matrix.csv | [MODE_CYLINDER_TWO_POINTS_RADIUS / 523](mode-matrix.csv#L91) |
| docs/mode-matrix.csv | [MODE_PRISM / 531](mode-matrix.csv#L92) |
| docs/mode-matrix.csv | [MODE_EXTRUSION / 532](mode-matrix.csv#L93) |
| docs/mode-matrix.csv | [MODE_PYRAMID / 533](mode-matrix.csv#L94) |
| docs/mode-matrix.csv | [MODE_CONIFY / 534](mode-matrix.csv#L95) |
| docs/mode-matrix.csv | [MODE_NET / 535](mode-matrix.csv#L96) |
| docs/mode-matrix.csv | [MODE_CUBE / 536](mode-matrix.csv#L97) |
| docs/mode-matrix.csv | [MODE_TETRAHEDRON / 537](mode-matrix.csv#L98) |
| docs/mode-matrix.csv | [MODE_SURFACE_OF_REVOLUTION / 538](mode-matrix.csv#L99) |
| docs/mode-matrix.csv | [MODE_ROTATEVIEW / 540](mode-matrix.csv#L100) |
| docs/mode-matrix.csv | [MODE_CIRCLE_POINT_RADIUS_DIRECTION / 550](mode-matrix.csv#L101) |
| docs/mode-matrix.csv | [MODE_CIRCLE_AXIS_POINT / 551](mode-matrix.csv#L102) |
| docs/mode-matrix.csv | [MODE_VOLUME / 560](mode-matrix.csv#L103) |
| docs/mode-matrix.csv | [MODE_ROTATE_AROUND_LINE / 570](mode-matrix.csv#L104) |
| docs/mode-matrix.csv | [MODE_MIRROR_AT_PLANE / 571](mode-matrix.csv#L105) |
| docs/options-matrix.csv | [Default style: Solids (polyhedra)](options-matrix.csv#L113) |
| docs/options-matrix.csv | [3D view](options-matrix.csv#L127) |
| docs/property-matrix.csv | [level_of_detail / all](property-matrix.csv#L54) |
| docs/property-matrix.csv | [line_type_hidden / all](property-matrix.csv#L57) |
| docs/property-matrix.csv | [fading / all](property-matrix.csv#L58) |
| docs/property-matrix.csv | [plane_equation_form / all](property-matrix.csv#L148) |
| crates/geo-golden/t-pairs-gaps.toml | [arithmetic/ArithmeticTest.java:226](../crates/geo-golden/t-pairs-gaps.toml#L17) |
| crates/geo-golden/t-pairs-gaps.toml | [arithmetic/ArithmeticTest.java:337](../crates/geo-golden/t-pairs-gaps.toml#L25) |
| crates/geo-golden/t-pairs-gaps.toml | [arithmetic/ArithmeticTest.java:338](../crates/geo-golden/t-pairs-gaps.toml#L33) |
| crates/geo-golden/t-pairs-gaps.toml | [arithmetic/ArithmeticTest.java:339](../crates/geo-golden/t-pairs-gaps.toml#L41) |
| crates/geo-golden/t-pairs-gaps.toml | [arithmetic/ArithmeticTest.java:489](../crates/geo-golden/t-pairs-gaps.toml#L49) |
| crates/geo-golden/t-pairs-gaps.toml | [arithmetic/ArithmeticTest.java:739](../crates/geo-golden/t-pairs-gaps.toml#L57) |
| crates/geo-golden/t-pairs-gaps.toml | [arithmetic/ArithmeticTest.java:779](../crates/geo-golden/t-pairs-gaps.toml#L65) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CmdImplicitSurfaceTest.java:38](../crates/geo-golden/t-pairs-gaps.toml#L73) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsIn2DAppTest.java:45](../crates/geo-golden/t-pairs-gaps.toml#L81) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1029](../crates/geo-golden/t-pairs-gaps.toml#L89) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1030](../crates/geo-golden/t-pairs-gaps.toml#L97) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1031](../crates/geo-golden/t-pairs-gaps.toml#L105) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1038](../crates/geo-golden/t-pairs-gaps.toml#L113) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1064](../crates/geo-golden/t-pairs-gaps.toml#L121) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1090](../crates/geo-golden/t-pairs-gaps.toml#L129) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1183](../crates/geo-golden/t-pairs-gaps.toml#L137) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1376](../crates/geo-golden/t-pairs-gaps.toml#L169) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1378](../crates/geo-golden/t-pairs-gaps.toml#L177) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1379](../crates/geo-golden/t-pairs-gaps.toml#L185) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1380](../crates/geo-golden/t-pairs-gaps.toml#L193) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1531](../crates/geo-golden/t-pairs-gaps.toml#L201) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1532](../crates/geo-golden/t-pairs-gaps.toml#L209) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1548](../crates/geo-golden/t-pairs-gaps.toml#L217) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1580](../crates/geo-golden/t-pairs-gaps.toml#L225) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:171](../crates/geo-golden/t-pairs-gaps.toml#L249) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:172](../crates/geo-golden/t-pairs-gaps.toml#L273) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:175](../crates/geo-golden/t-pairs-gaps.toml#L289) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:176](../crates/geo-golden/t-pairs-gaps.toml#L305) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:177](../crates/geo-golden/t-pairs-gaps.toml#L313) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:178](../crates/geo-golden/t-pairs-gaps.toml#L353) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:183](../crates/geo-golden/t-pairs-gaps.toml#L393) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:184](../crates/geo-golden/t-pairs-gaps.toml#L417) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:187](../crates/geo-golden/t-pairs-gaps.toml#L465) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:188](../crates/geo-golden/t-pairs-gaps.toml#L473) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:189](../crates/geo-golden/t-pairs-gaps.toml#L481) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:190](../crates/geo-golden/t-pairs-gaps.toml#L489) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1928](../crates/geo-golden/t-pairs-gaps.toml#L497) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:1929](../crates/geo-golden/t-pairs-gaps.toml#L505) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2214](../crates/geo-golden/t-pairs-gaps.toml#L521) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2217](../crates/geo-golden/t-pairs-gaps.toml#L529) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2223](../crates/geo-golden/t-pairs-gaps.toml#L537) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2224](../crates/geo-golden/t-pairs-gaps.toml#L545) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2228](../crates/geo-golden/t-pairs-gaps.toml#L553) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2267](../crates/geo-golden/t-pairs-gaps.toml#L561) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2483](../crates/geo-golden/t-pairs-gaps.toml#L713) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2484](../crates/geo-golden/t-pairs-gaps.toml#L721) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2485](../crates/geo-golden/t-pairs-gaps.toml#L729) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2486](../crates/geo-golden/t-pairs-gaps.toml#L737) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2488](../crates/geo-golden/t-pairs-gaps.toml#L745) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2583](../crates/geo-golden/t-pairs-gaps.toml#L753) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2603](../crates/geo-golden/t-pairs-gaps.toml#L761) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2604](../crates/geo-golden/t-pairs-gaps.toml#L769) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2605](../crates/geo-golden/t-pairs-gaps.toml#L777) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2606](../crates/geo-golden/t-pairs-gaps.toml#L785) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2607](../crates/geo-golden/t-pairs-gaps.toml#L793) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2608](../crates/geo-golden/t-pairs-gaps.toml#L801) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2795](../crates/geo-golden/t-pairs-gaps.toml#L831) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2810](../crates/geo-golden/t-pairs-gaps.toml#L839) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2814](../crates/geo-golden/t-pairs-gaps.toml#L847) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2816](../crates/geo-golden/t-pairs-gaps.toml#L855) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2818](../crates/geo-golden/t-pairs-gaps.toml#L863) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2822](../crates/geo-golden/t-pairs-gaps.toml#L871) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2827](../crates/geo-golden/t-pairs-gaps.toml#L879) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2828](../crates/geo-golden/t-pairs-gaps.toml#L887) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2831](../crates/geo-golden/t-pairs-gaps.toml#L895) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2832](../crates/geo-golden/t-pairs-gaps.toml#L903) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2833](../crates/geo-golden/t-pairs-gaps.toml#L911) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2834](../crates/geo-golden/t-pairs-gaps.toml#L919) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2835](../crates/geo-golden/t-pairs-gaps.toml#L927) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2836](../crates/geo-golden/t-pairs-gaps.toml#L935) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2838](../crates/geo-golden/t-pairs-gaps.toml#L943) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2881](../crates/geo-golden/t-pairs-gaps.toml#L951) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:2923](../crates/geo-golden/t-pairs-gaps.toml#L959) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3118](../crates/geo-golden/t-pairs-gaps.toml#L967) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3119](../crates/geo-golden/t-pairs-gaps.toml#L975) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3122](../crates/geo-golden/t-pairs-gaps.toml#L983) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3125](../crates/geo-golden/t-pairs-gaps.toml#L991) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3126](../crates/geo-golden/t-pairs-gaps.toml#L999) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3129](../crates/geo-golden/t-pairs-gaps.toml#L1007) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3132](../crates/geo-golden/t-pairs-gaps.toml#L1015) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3137](../crates/geo-golden/t-pairs-gaps.toml#L1023) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3138](../crates/geo-golden/t-pairs-gaps.toml#L1031) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3147](../crates/geo-golden/t-pairs-gaps.toml#L1039) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3213](../crates/geo-golden/t-pairs-gaps.toml#L1047) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3214](../crates/geo-golden/t-pairs-gaps.toml#L1055) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3215](../crates/geo-golden/t-pairs-gaps.toml#L1063) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3216](../crates/geo-golden/t-pairs-gaps.toml#L1071) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3217](../crates/geo-golden/t-pairs-gaps.toml#L1079) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3218](../crates/geo-golden/t-pairs-gaps.toml#L1087) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3219](../crates/geo-golden/t-pairs-gaps.toml#L1095) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3224](../crates/geo-golden/t-pairs-gaps.toml#L1103) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3225](../crates/geo-golden/t-pairs-gaps.toml#L1111) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3282](../crates/geo-golden/t-pairs-gaps.toml#L1119) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3283](../crates/geo-golden/t-pairs-gaps.toml#L1127) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3363](../crates/geo-golden/t-pairs-gaps.toml#L1135) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3662](../crates/geo-golden/t-pairs-gaps.toml#L1143) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3892](../crates/geo-golden/t-pairs-gaps.toml#L1191) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3912](../crates/geo-golden/t-pairs-gaps.toml#L1199) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3913](../crates/geo-golden/t-pairs-gaps.toml#L1207) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3914](../crates/geo-golden/t-pairs-gaps.toml#L1215) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:3986](../crates/geo-golden/t-pairs-gaps.toml#L1223) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4024](../crates/geo-golden/t-pairs-gaps.toml#L1231) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4025](../crates/geo-golden/t-pairs-gaps.toml#L1239) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4028](../crates/geo-golden/t-pairs-gaps.toml#L1247) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4030](../crates/geo-golden/t-pairs-gaps.toml#L1255) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4031](../crates/geo-golden/t-pairs-gaps.toml#L1263) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4033](../crates/geo-golden/t-pairs-gaps.toml#L1271) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4042](../crates/geo-golden/t-pairs-gaps.toml#L1279) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4045](../crates/geo-golden/t-pairs-gaps.toml#L1287) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4046](../crates/geo-golden/t-pairs-gaps.toml#L1295) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4047](../crates/geo-golden/t-pairs-gaps.toml#L1303) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4048](../crates/geo-golden/t-pairs-gaps.toml#L1311) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4062](../crates/geo-golden/t-pairs-gaps.toml#L1319) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4069](../crates/geo-golden/t-pairs-gaps.toml#L1327) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4072](../crates/geo-golden/t-pairs-gaps.toml#L1335) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4081](../crates/geo-golden/t-pairs-gaps.toml#L1343) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4093](../crates/geo-golden/t-pairs-gaps.toml#L1351) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4096](../crates/geo-golden/t-pairs-gaps.toml#L1359) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:417](../crates/geo-golden/t-pairs-gaps.toml#L1367) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:418](../crates/geo-golden/t-pairs-gaps.toml#L1375) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:419](../crates/geo-golden/t-pairs-gaps.toml#L1383) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:420](../crates/geo-golden/t-pairs-gaps.toml#L1391) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:423](../crates/geo-golden/t-pairs-gaps.toml#L1399) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:424](../crates/geo-golden/t-pairs-gaps.toml#L1407) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4352](../crates/geo-golden/t-pairs-gaps.toml#L1431) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4369](../crates/geo-golden/t-pairs-gaps.toml#L1447) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4370](../crates/geo-golden/t-pairs-gaps.toml#L1455) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4371](../crates/geo-golden/t-pairs-gaps.toml#L1463) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4373](../crates/geo-golden/t-pairs-gaps.toml#L1471) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4378](../crates/geo-golden/t-pairs-gaps.toml#L1479) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4555](../crates/geo-golden/t-pairs-gaps.toml#L1519) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4665](../crates/geo-golden/t-pairs-gaps.toml#L1567) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4742](../crates/geo-golden/t-pairs-gaps.toml#L1575) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4751](../crates/geo-golden/t-pairs-gaps.toml#L1583) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4752](../crates/geo-golden/t-pairs-gaps.toml#L1591) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4753](../crates/geo-golden/t-pairs-gaps.toml#L1599) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4769](../crates/geo-golden/t-pairs-gaps.toml#L1607) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4872](../crates/geo-golden/t-pairs-gaps.toml#L1615) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:536](../crates/geo-golden/t-pairs-gaps.toml#L1727) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:538](../crates/geo-golden/t-pairs-gaps.toml#L1735) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:546](../crates/geo-golden/t-pairs-gaps.toml#L1743) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:548](../crates/geo-golden/t-pairs-gaps.toml#L1751) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:681](../crates/geo-golden/t-pairs-gaps.toml#L1767) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:684](../crates/geo-golden/t-pairs-gaps.toml#L1775) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:69](../crates/geo-golden/t-pairs-gaps.toml#L1783) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:70](../crates/geo-golden/t-pairs-gaps.toml#L1791) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:815](../crates/geo-golden/t-pairs-gaps.toml#L1815) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:907](../crates/geo-golden/t-pairs-gaps.toml#L1823) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:910](../crates/geo-golden/t-pairs-gaps.toml#L1831) |
| crates/geo-golden/t-pairs-gaps.toml | [kernelND/GeoSurfaceCartesian3DTest.java:55](../crates/geo-golden/t-pairs-gaps.toml#L2081) |

## Step 6. Exports other than GIF and printing

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [`ExportImage` in scripts](../DIFFERENCES.md?plain=1#L48) |
| DIFFERENCES.md (prose) | [Ctrl+Shift+M, Ctrl+Shift+T, Ctrl+Shift+W](../DIFFERENCES.md?plain=1#L507) |
| DIFFERENCES.md (prose) | [Ctrl+Shift+U](../DIFFERENCES.md?plain=1#L508) |
| DIFFERENCES.md (prose) | [Ctrl+P](../DIFFERENCES.md?plain=1#L509) |
| docs/script-commands.csv | [ExportImage / 1 (type png; the default)](script-commands.csv#L135) |
| docs/script-commands.csv | [ExportImage / 2 (type svg)](script-commands.csv#L136) |
| docs/script-commands.csv | [ExportImage / 3 (type pdf)](script-commands.csv#L137) |
| docs/options-matrix.csv | [Picture export defaults](options-matrix.csv#L125) |
| docs/options-matrix.csv | [Print preview defaults](options-matrix.csv#L126) |

## Step 7. Languages

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [Digits other than `0`-`9`](../DIFFERENCES.md?plain=1#L17) |
| DIFFERENCES.md (prose) | [Names and descriptions](../DIFFERENCES.md?plain=1#L382) |
| DIFFERENCES.md (prose) | [Kept only (languages)](../DIFFERENCES.md?plain=1#L447) |
| DIFFERENCES.md (prose) | [Tooltips of objects](../DIFFERENCES.md?plain=1#L452) |
| docs/options-matrix.csv | [Language](options-matrix.csv#L5) |
| docs/options-matrix.csv | [Tooltip language](options-matrix.csv#L15) |
| docs/options-matrix.csv | [Localized digits](options-matrix.csv#L19) |
| docs/options-matrix.csv | [Localized labels](options-matrix.csv#L20) |
| docs/options-matrix.csv | [Virtual keyboard language](options-matrix.csv#L21) |
| docs/options-matrix.csv | [Language translations](options-matrix.csv#L130) |

## Step 8. JavaScript

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [JavaScript listeners](../DIFFERENCES.md?plain=1#L351) |
| DIFFERENCES.md (prose) | [Running an object's JavaScript event](../DIFFERENCES.md?plain=1#L425) |
| docs/property-matrix.csv | [script_click / all](property-matrix.csv#L158) |
| docs/property-matrix.csv | [script_update / all](property-matrix.csv#L159) |
| docs/property-matrix.csv | [script_drag_end / all](property-matrix.csv#L160) |
| docs/property-matrix.csv | [script_change / all](property-matrix.csv#L161) |
| docs/property-matrix.csv | [global_javascript / all](property-matrix.csv#L163) |

## Step 9. Online and Notes

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [Object kinds](../DIFFERENCES.md?plain=1#L342) |
| DIFFERENCES.md (prose) | [Inline text, mind maps and media](../DIFFERENCES.md?plain=1#L349) |
| DIFFERENCES.md (prose) | [Open an online material’s HTML file](../DIFFERENCES.md?plain=1#L519) |
| DIFFERENCES.md (Verified t-pairs gap families) | [commands/CommandsTest.java:4980](../DIFFERENCES.md?plain=1#L757) |
| docs/command-matrix.csv | [TableToChart](command-matrix.csv#L555) |
| docs/command-matrix.csv | [Stadium](command-matrix.csv#L562) |
| docs/script-commands.csv | [SetPerspective / 4 (undocumented)](script-commands.csv#L99) |
| docs/mode-matrix.csv | [MODE_SELECT_MOW / 78](mode-matrix.csv#L78) |
| docs/mode-matrix.csv | [MODE_GRASPABLE_MATH / 79](mode-matrix.csv#L79) |
| docs/mode-matrix.csv | [MODE_PHOTO_LIBRARY / 80](mode-matrix.csv#L80) |
| docs/mode-matrix.csv | [MODE_SHAPE_LINE / 101](mode-matrix.csv#L129) |
| docs/mode-matrix.csv | [MODE_SHAPE_TRIANGLE / 102](mode-matrix.csv#L130) |
| docs/mode-matrix.csv | [MODE_SHAPE_SQUARE / 103](mode-matrix.csv#L131) |
| docs/mode-matrix.csv | [MODE_SHAPE_RECTANGLE / 104](mode-matrix.csv#L132) |
| docs/mode-matrix.csv | [MODE_SHAPE_PENTAGON / 106](mode-matrix.csv#L133) |
| docs/mode-matrix.csv | [MODE_SHAPE_FREEFORM / 107](mode-matrix.csv#L134) |
| docs/mode-matrix.csv | [MODE_SHAPE_CIRCLE / 108](mode-matrix.csv#L135) |
| docs/mode-matrix.csv | [MODE_SHAPE_ELLIPSE / 109](mode-matrix.csv#L136) |
| docs/mode-matrix.csv | [MODE_ERASER / 110](mode-matrix.csv#L137) |
| docs/mode-matrix.csv | [MODE_HIGHLIGHTER / 111](mode-matrix.csv#L138) |
| docs/mode-matrix.csv | [MODE_VIDEO / 115](mode-matrix.csv#L139) |
| docs/mode-matrix.csv | [MODE_AUDIO / 116](mode-matrix.csv#L140) |
| docs/mode-matrix.csv | [MODE_CALCULATOR / 117](mode-matrix.csv#L141) |
| docs/mode-matrix.csv | [MODE_CAMERA / 118](mode-matrix.csv#L142) |
| docs/mode-matrix.csv | [MODE_PDF / 119](mode-matrix.csv#L143) |
| docs/mode-matrix.csv | [MODE_EXTENSION / 120](mode-matrix.csv#L144) |
| docs/mode-matrix.csv | [MODE_MEDIA_TEXT / 121](mode-matrix.csv#L145) |
| docs/mode-matrix.csv | [MODE_MASK / 122](mode-matrix.csv#L146) |
| docs/mode-matrix.csv | [MODE_TABLE / 123](mode-matrix.csv#L147) |
| docs/mode-matrix.csv | [MODE_EQUATION / 124](mode-matrix.csv#L148) |
| docs/mode-matrix.csv | [MODE_MIND_MAP / 126](mode-matrix.csv#L149) |
| docs/mode-matrix.csv | [MODE_RULER / 127](mode-matrix.csv#L150) |
| docs/mode-matrix.csv | [MODE_PROTRACTOR / 128](mode-matrix.csv#L151) |
| docs/mode-matrix.csv | [MODE_TRIANGLE_PROTRACTOR / 129](mode-matrix.csv#L152) |
| docs/mode-matrix.csv | [MODE_SHAPE_STADIUM / 130](mode-matrix.csv#L153) |
| docs/mode-matrix.csv | [MODE_SHAPE_PARALLELOGRAM / 131](mode-matrix.csv#L154) |
| docs/mode-matrix.csv | [MODE_SHAPE_CURVE / 132](mode-matrix.csv#L155) |
| docs/mode-matrix.csv | [MODE_STICKY_NOTE / 133](mode-matrix.csv#L156) |
| docs/options-matrix.csv | [Online and account settings](options-matrix.csv#L131) |
| docs/options-matrix.csv | [Notes (whiteboard tools)](options-matrix.csv#L132) |
| docs/property-matrix.csv | [inline_text_frame / all](property-matrix.csv#L164) |
| docs/property-matrix.csv | [media_embedded / all](property-matrix.csv#L165) |
| crates/geo-golden/t-pairs-gaps.toml | [commands/CommandsTest.java:4980](../crates/geo-golden/t-pairs-gaps.toml#L1719) |

## Sound

| Ledger | Entry |
| --- | --- |
| DIFFERENCES.md (prose) | [Audio output of `PlaySound` and `ReadText`](../DIFFERENCES.md?plain=1#L45) |
| docs/script-commands.csv | [PlaySound / 1a](script-commands.csv#L118) |
| docs/script-commands.csv | [PlaySound / 1b](script-commands.csv#L119) |
| docs/script-commands.csv | [PlaySound / 1c (undocumented)](script-commands.csv#L120) |
| docs/script-commands.csv | [PlaySound / 2a](script-commands.csv#L121) |
| docs/script-commands.csv | [PlaySound / 2b (undocumented)](script-commands.csv#L122) |
| docs/script-commands.csv | [PlaySound / 2c (undocumented)](script-commands.csv#L123) |
| docs/script-commands.csv | [PlaySound / 3a](script-commands.csv#L124) |
| docs/script-commands.csv | [PlaySound / 3b (undocumented)](script-commands.csv#L125) |
| docs/script-commands.csv | [PlaySound / 4](script-commands.csv#L126) |
| docs/script-commands.csv | [ReadText / 1](script-commands.csv#L127) |
