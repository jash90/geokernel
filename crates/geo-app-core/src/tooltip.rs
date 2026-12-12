//! The tooltip of an object in words (`GeoElement.getLongDescriptionHTML`):
//! the type and the label, and for a dependent object what made it. The
//! words are those of the Polish menu of the reference
//! (`menu_pl.properties`, `command_pl.properties`).

use geo_kernel::algo::point::CoordMode;
use geo_kernel::kernel::{Construction, Id};
use geo_kernel::{ConicType, Kind};

/// The three parts of a tooltip: the type, the label in the colour of the
/// object (with the value of a point) and what made the object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub kind: &'static str,
    pub name: String,
    pub rest: String,
}

impl Words {
    pub fn text(&self) -> String {
        format!("{} {}{}", self.kind, self.name, self.rest)
    }
}

/// `getLongDescriptionHTML`: a free object, a point and a text give their
/// type and label (`getNameDescriptionHTML`), with the value of a point when
/// the first graphics view shows its axes; another object adds what made it
/// (`AlgoElement.toString`). `definition` is the right side of the object's
/// line, empty for a free object.
pub fn words(c: &Construction, id: Id, definition: &str, axes_shown: bool) -> Words {
    let kind = c.kind(id);
    let mut name = c.label(id).to_owned();
    if kind == Kind::Point && axes_shown {
        name.push_str(&crate::describe::object_text(c, id));
    }
    let named = c.def(id).is_free()
        || definition.is_empty()
        || matches!(kind, Kind::Point | Kind::Text | Kind::PenStroke);
    let rest = if named {
        String::new()
    } else {
        format!(": {}", made_by(c, definition))
    };
    Words {
        kind: type_name(c, id),
        name,
        rest,
    }
}

/// [`words`] as one line.
pub fn description(c: &Construction, id: Id, definition: &str, axes_shown: bool) -> String {
    words(c, id, definition, axes_shown).text()
}

/// The colour of the label (`GeoElement.getAlgebraColor`,
/// `GColor.updateForWhiteBackground`): the colour of the object, darkened
/// in steps of 5 until it has a contrast of 4.5 to white, else black.
pub fn algebra_color([r, g, b]: [u8; 3]) -> [u8; 3] {
    let luminance = |[r, g, b]: [u8; 3]| {
        let part = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b)
    };
    // the contrast of white (luminance 1) to `rgb`
    let contrast = |rgb| 1.05 / (luminance(rgb) + 0.05);
    let mut color = [r, g, b];
    let mut step = 0u8;
    while contrast(color) < 4.5 && step < 50 {
        let darker = |v: u8| v.saturating_sub(5 * step);
        color = [darker(r), darker(g), darker(b)];
        step += 1;
    }
    if contrast(color) < 4.5 {
        [0, 0, 0]
    } else {
        color
    }
}

/// `getMenu(getTypeString())`.
pub fn type_name(c: &Construction, id: Id) -> &'static str {
    match c.kind(id) {
        Kind::Point if c.coordinate_mode(id) == Some(CoordMode::Complex) => "Liczba zespolona",
        Kind::Point => "Punkt",
        Kind::Line => "Prosta",
        Kind::Segment => "Odcinek",
        Kind::Ray => "Półprosta",
        Kind::Vector => "Wektor",
        Kind::Circle | Kind::Conic => match c.conic(id).map(|conic| conic.ty) {
            Some(ConicType::Circle) => "Okrąg",
            Some(ConicType::DoubleLine) => "Podwójna linia",
            Some(ConicType::Ellipse) => "Elipsa",
            Some(ConicType::Empty) => "Zbiór pusty",
            Some(ConicType::Hyperbola) => "Hiperbola",
            Some(ConicType::IntersectingLines) => "Proste przecinające się",
            Some(ConicType::Parabola) => "Parabola",
            Some(ConicType::ParallelLines) => "Proste równoległe",
            Some(ConicType::SinglePoint) => "Punkt",
            Some(ConicType::NotClassified) => "Stożkowa",
            None if c.kind(id) == Kind::Circle => "Okrąg",
            None => "Stożkowa",
        },
        Kind::Arc => "Łuk",
        Kind::Sector => "Wycinek kołowy",
        Kind::Number => "Liczba",
        Kind::Angle => "Kąt",
        Kind::Boolean => "Wielkość boolowska",
        Kind::Function | Kind::FunctionNVar
            if c.is_line_inequality(id) || c.is_plane_inequality(id) =>
        {
            "Nierówność"
        }
        Kind::Function | Kind::FunctionNVar => "Funkcja",
        Kind::Text => "Tekst",
        Kind::Polygon => match c.vertices(id).take(7).count() {
            3 => "Trójkąt",
            4 => "Czworokąt",
            5 => "Pięciokąt",
            6 => "Sześciokąt",
            _ => "Wielokąt",
        },
        Kind::PolyLine => "Łamana",
        Kind::List => "Lista",
        Kind::Locus => "Miejsce geometryczne",
        Kind::Curve => "Krzywa Parametryczna",
        Kind::ImplicitCurve => "Krzywa domyślna",
        Kind::Button => "Przycisk",
        Kind::InputBox => "Pole tekstowe",
        Kind::Image => "Obraz",
        Kind::PieChart => "Wykres kołowy",
        Kind::PenStroke => "ObiektyRysowane",
        // a kind added later; `Default` has no Polish name either
        _ => "Default",
    }
}

/// What made the object (`AlgoElement.toString`): the sentence of the
/// algorithms that have one, else the definition with the Polish names of
/// the commands (`getDefinition` with `localizeCmds`).
pub(crate) fn made_by(c: &Construction, definition: &str) -> String {
    sentence(c, definition).unwrap_or_else(|| localized_commands(definition))
}

/// The sentences of the algorithms whose `toString` is their own; only
/// those that make no point, as a point has no sentence in its tooltip.
fn sentence(c: &Construction, definition: &str) -> Option<String> {
    let (name, args) = geo_kernel::script::split_call(definition)?;
    let kind = |i: usize| -> Option<Kind> {
        let arg = args.get(i)?.trim();
        match c.id(arg) {
            Some(id) => Some(c.kind(id)),
            None if arg.parse::<f64>().is_ok() => Some(Kind::Number),
            None => None,
        }
    };
    let is = |i: usize, kinds: &[Kind]| kind(i).is_some_and(|k| kinds.contains(&k));
    const LINES: &[Kind] = &[Kind::Line, Kind::Segment, Kind::Ray];
    const CONICS: &[Kind] = &[Kind::Circle, Kind::Conic];
    let point = |i: usize| is(i, &[Kind::Point]);
    let fill = |pattern: &str, order: &[usize]| -> Option<String> {
        let mut text = pattern.to_owned();
        for (slot, &i) in order.iter().enumerate() {
            text = text.replace(&format!("%{slot}"), args.get(i)?.trim());
        }
        Some(text)
    };
    let n = args.len();
    match name {
        // SegmentAB
        "Segment" if n >= 2 && point(0) && point(1) => fill("Odcinek %0, %1", &[0, 1]),
        // LineAB, LineThroughAParallelToB, LineThroughAwithDirectionB
        "Line" if n == 2 && point(0) && point(1) => fill("Prosta %0, %1", &[0, 1]),
        "Line" if n == 2 && point(0) && is(1, LINES) => {
            fill("Prosta przechodząca przez %0 równoległa do %1", &[0, 1])
        }
        "Line" if n == 2 && point(0) && is(1, &[Kind::Vector]) => {
            fill("Prosta przechodząca przez %0 o kierunku %1", &[0, 1])
        }
        // RayThroughAB, RayThroughAWithDirectionB
        "Ray" if n == 2 && point(0) && point(1) => fill("Półprosta przez %0, %1", &[0, 1]),
        "Ray" if n == 2 && point(0) && is(1, &[Kind::Vector]) => {
            fill("Półprosta przez %0 o kierunku %1", &[0, 1])
        }
        // LineThroughAPerpendicularToB
        "PerpendicularLine" | "OrthogonalLine" if n == 2 && point(0) => {
            fill("Prosta przechodząca przez %0 prostopadła do %1", &[0, 1])
        }
        // LineBisectorOfA: the labels of two points follow each other
        "PerpendicularBisector" | "LineBisector" if n == 1 => fill("Symetralna %0", &[0]),
        "PerpendicularBisector" | "LineBisector" if n == 2 && point(0) && point(1) => {
            Some(format!("Symetralna {}{}", args[0].trim(), args[1].trim()))
        }
        // AngleBisectorOfABC, AngleBisectorOfAB
        "AngleBisector" | "AngularBisector" if n == 3 => {
            fill("Dwusieczna kąta z %0, %1, %2", &[0, 1, 2])
        }
        "AngleBisector" | "AngularBisector" if n == 2 && is(0, LINES) => {
            fill("Dwusieczna kąta z %0, %1", &[0, 1])
        }
        // CircleThroughAwithCenterB, CircleWithCenterAandRadiusB, CircleThroughABC
        "Circle" if n == 2 && point(0) && point(1) => fill("Okrąg przez %0 o środku %1", &[1, 0]),
        "Circle" if n == 2 && point(0) => fill("Okrąg o środku %0 i promieniu %1", &[0, 1]),
        "Circle" if n == 3 && point(0) && point(1) && point(2) => {
            fill("Okrąg przez %0, %1, %2", &[0, 1, 2])
        }
        // SemicircleThroughAandB
        "Semicircle" if n == 2 => fill("Półokrąg przez %0 i %1", &[0, 1]),
        // ConicThroughABCDE, ConicFromCoeffListA
        "Conic" if n == 5 => fill("Stożkowa przez %0, %1, %2, %3, %4", &[0, 1, 2, 3, 4]),
        "Conic" if n == 1 && is(0, &[Kind::List]) => fill("Stożkowa z %0", &[0]),
        // EllipseWithFociABPassingThroughC, EllipseWithFociABandFirstAxisLengthC
        "Ellipse" if n == 3 && point(2) => fill(
            "Elipsa z ogniskami %0, %1 przechodząca przez %2",
            &[0, 1, 2],
        ),
        "Ellipse" if n == 3 => fill("Elipsa z ogniskami %0, %1 i osi wielkiej %2", &[0, 1, 2]),
        "Hyperbola" if n == 3 && point(2) => fill(
            "Hiperbola z ogniskami %0, %1 przechodząca przez %2",
            &[0, 1, 2],
        ),
        "Hyperbola" if n == 3 => fill("Hiperbola z ogniskami %0, %1 i osi wielkiej %2", &[0, 1, 2]),
        // ParabolaWithFocusAandDirectrixB
        "Parabola" if n == 2 && point(0) => fill("Parabola o ognisku %0 i kierownicy %1", &[0, 1]),
        // TangentToAThroughB, TangentToAParallelToB, CommonTangentOfCirclesAandB
        "Tangent" if n == 2 && point(0) && is(1, CONICS) => fill("Styczna do %0 przez %1", &[1, 0]),
        "Tangent" if n == 2 && is(0, &[Kind::Line]) && is(1, CONICS) => {
            fill("Styczna do %0 równoległa do %1", &[1, 0])
        }
        "Tangent" if n == 2 && is(0, CONICS) && is(1, CONICS) => {
            fill("Wspólna styczna do stożkowej %0 i %1", &[0, 1])
        }
        // PolarLineOfARelativeToB
        "Polar" if n == 2 && point(0) && is(1, CONICS) => {
            fill("Krzywa biegunowa %0 względna do %1", &[0, 1])
        }
        // DiameterOfAConjugateToB
        "ConjugateDiameter" | "Diameter" if n == 2 && is(1, CONICS) => {
            fill("Średnice sprzężone od %0 do %1", &[1, 0])
        }
        // DistanceOfAandB
        "Distance" if n == 2 => fill("Odległość między %0 i %1", &[0, 1]),
        // LengthOfA, ArcLengthOfA
        "Length" if n == 1 && is(0, &[Kind::Segment, Kind::Vector]) => fill("Długość %0", &[0]),
        "Length" if n == 1 && is(0, &[Kind::Arc]) => fill("Długość łuku %0", &[0]),
        // SlopeOfA, RadiusOfA
        "Slope" if n == 1 && is(0, LINES) => fill("Nachylenie %0", &[0]),
        "Radius" if n == 1 => fill("Promień %0", &[0]),
        // AngleBetweenABC, AngleBetweenAB, AngleOfA, AnglesOfA
        "Angle" if n == 3 && point(0) && point(1) && point(2) => {
            fill("Kąt pomiędzy %0, %1, %2", &[0, 1, 2])
        }
        "Angle" if n == 2 && (is(0, LINES) || is(0, &[Kind::Vector])) => {
            fill("Kąt pomiędzy %0, %1", &[0, 1])
        }
        "Angle" if n == 1 && is(0, &[Kind::Polygon]) => fill("Kąty z %0", &[0]),
        "Angle" if n == 1 && is(0, &[Kind::Vector, Kind::Point, Kind::Circle, Kind::Conic]) => {
            fill("Kąt z %0", &[0])
        }
        // DirectionOfA, UnitVectorOfA
        "Direction" if n == 1 => fill("Kierunek %0", &[0]),
        "UnitVector" if n == 1 => fill("Wektor jednostkowy do %0", &[0]),
        // UnitVectorPerpendicularToA, VectorPerpendicularToA
        "UnitPerpendicularVector" | "UnitOrthogonalVector" if n == 1 => {
            fill("Wektor jednostkowy prostopadły do %0", &[0])
        }
        "PerpendicularVector" | "OrthogonalVector" if n == 1 => {
            fill("Wektor prostopadły do %0", &[0])
        }
        // AMirroredAtB, ARotatedByAngleB, ADilatedByFactorBfromC
        "Reflect" | "Mirror" if n == 2 => fill("%0 Symetryczny z %1", &[0, 1]),
        "Rotate" if n == 2 || n == 3 => fill("%0 obrócony o kąt %1", &[0, 1]),
        "Dilate" if n == 3 => fill("%0 jednokładność o skali %1 i środku %2", &[0, 1, 2]),
        "Dilate" if n == 2 => fill("%0 jednokładność o skali %1 i środku %2", &[0, 1])
            .map(|t| t.replace("%2", "(0, 0)")),
        // TranslationOfAtoB, TranslationOfAbyB
        "Translate" if n == 2 && is(0, &[Kind::Vector]) && point(1) => {
            fill("Translacja z %0 do %1", &[0, 1])
        }
        "Translate" if n == 2 => fill("Translacja %0 przez %1", &[0, 1]),
        // PolygonA
        "Polygon" if n >= 3 && (0..n).all(point) => Some(format!(
            "Wielokąt {}",
            args.iter().map(|a| a.trim()).collect::<Vec<_>>().join(", ")
        )),
        "Polygon" if n == 1 && is(0, &[Kind::List]) => fill("Wielokąt %0", &[0]),
        // FunctionAonIntervalBC
        "Function" if n == 3 => fill("Funkcja %0 w przedziale [%1, %2]", &[0, 1, 2]),
        _ => None,
    }
}

/// The definition with the Polish name of every command in it.
fn localized_commands(definition: &str) -> String {
    let mut out = String::with_capacity(definition.len());
    let mut rest = definition;
    let mut quoted = false;
    while let Some(c) = rest.chars().next() {
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && c.is_ascii_alphabetic() {
            let end = rest
                .find(|ch: char| !ch.is_ascii_alphanumeric())
                .unwrap_or(rest.len());
            let (word, after) = rest.split_at(end);
            let call = after.trim_start().starts_with(['(', '[']);
            let name = call
                .then(|| {
                    COMMANDS_PL
                        .binary_search_by(|(english, _)| english.cmp(&word))
                        .ok()
                })
                .flatten()
                .map_or(word, |at| COMMANDS_PL[at].1);
            out.push_str(name);
            rest = after;
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The commands of `docs/command-matrix.csv` whose Polish name differs, from
/// `command_pl.properties` of the reference, sorted by the English name.
const COMMANDS_PL: &[(&str, &str)] = &[
    ("ANOVA", "AnalizaWariancji"),
    ("AffineRatio", "StosunekAfiniczny"),
    ("Angle", "Kąt"),
    ("AngularBisector", "Dwusieczna"),
    ("Append", "Dołącz"),
    ("ApplyMatrix", "ZastosujMacierz"),
    ("Arc", "Łuk"),
    ("AreCollinear", "SąWspółliniowe"),
    ("AreConcurrent", "SąWspółbieżne"),
    ("AreConcyclic", "LeżąNaOkręgu"),
    ("AreCongruent", "SąPrzystające"),
    ("AreEqual", "SąRówne"),
    ("AreParallel", "SąRównoległe"),
    ("ArePerpendicular", "SąProstopadłe"),
    ("Area", "Pole"),
    ("Assume", "Załóż"),
    ("Asymptote", "Asymptota"),
    ("AttachCopyToView", "DołączKopięDoWidoku"),
    ("Axes", "Osie"),
    ("AxisStepX", "JednostkaOsiX"),
    ("AxisStepY", "JednostkaOsiY"),
    ("BarChart", "DiagramKolumnowy"),
    ("Barycenter", "ŚrodekMasy"),
    ("Bernoulli", "RozkładBernoulliego"),
    ("BetaDist", "RozkładBeta"),
    ("Binomial", "SymbolNewtona"),
    ("BinomialDist", "RozkładDwumianowy"),
    ("Bottom", "Dół"),
    ("BoxPlot", "WykresPudełkowy"),
    ("Button", "Przycisk"),
    ("CASLoaded", "ZaładowanyCAS"),
    ("CFactor", "ZRozkładWielomianu"),
    ("CIFactor", "ZRozkładWielomianuNiewymierny"),
    ("CSolutions", "ZRozwiązania"),
    ("CSolve", "ZRozwiąż"),
    ("Cauchy", "RozkładCauchy"),
    ("Cell", "Komórka"),
    ("CellRange", "ZakresKomórek"),
    ("Center", "Środek"),
    ("CenterView", "WidokCentralny"),
    ("Centroid", "ŚrodekGeometryczny"),
    ("CharacteristicPolynomial", "WielomianCharakterystyczny"),
    ("Checkbox", "PoleWyboru"),
    ("ChiSquared", "RozkładChiKwadrat"),
    ("ChiSquaredTest", "TestChiKwadrat"),
    ("Circle", "Okrąg"),
    ("CircleArc", "ŁukOkręgu"),
    ("CircleSector", "WycinekKoła"),
    ("CircumcircleArc", "ŁukOkręguOpisanego"),
    ("CircumcircleSector", "WycinekKołaOpisanego"),
    ("Circumference", "DługośćKrzywej"),
    ("Classes", "Klasy"),
    ("ClosestPoint", "NajbliższyPunkt"),
    ("ClosestPointRegion", "NajbliższyPunktObszaru"),
    ("Coefficients", "Współczynniki"),
    ("Column", "Kolumna"),
    ("ColumnName", "NazwaKolumny"),
    ("CommonDenominator", "WspólnyMianownik"),
    ("CompleteSquare", "PostaćKanoniczna"),
    ("ComplexRoot", "PierwiastekZespolony"),
    ("Cone", "Stożek"),
    ("ConeInfinite", "StożekNieskończony"),
    ("Conic", "KrzywaStożkowa"),
    ("ConstructionStep", "KrokKonstrukcji"),
    ("ContingencyTable", "TablicaWielodzielcza"),
    ("ContinuedFraction", "UłamekŁańcuchowy"),
    ("ConvexHull", "OtoczkaWypukła"),
    ("CopyFreeObject", "KopiujObiektSwobodny"),
    ("Corner", "Narożnik"),
    ("CountIf", "LiczJeżeli"),
    ("Covariance", "Kowariancja"),
    ("Cross", "IloczynWektorowy"),
    ("CrossRatio", "StosunekAnharmoniczny"),
    ("Cube", "Sześcian"),
    ("Cubic", "KrzywaTrzeciegoStopnia"),
    ("Curvature", "Krzywizna"),
    ("CurvatureVector", "WektorKrzywizny"),
    ("CurveCartesian", "Krzywa"),
    ("Cylinder", "Walec"),
    ("CylinderInfinite", "WalecNieskończony"),
    ("DataFunction", "FunkcjaZDanych"),
    ("Defined", "CzyZdefiniowany"),
    ("Degree", "Stopień"),
    ("DelauneyTriangulation", "TriangulacjaDelaunaya"),
    ("Delete", "Usuń"),
    ("Denominator", "Mianownik"),
    ("Derivative", "Pochodna"),
    ("Determinant", "Wyznacznik"),
    ("Diameter", "ŚrednicaSprzężona"),
    ("Difference", "Różnica"),
    ("Dilate", "Jednokładność"),
    ("Dimension", "Wymiar"),
    ("Direction", "Kierunek"),
    ("Directrix", "Kierownica"),
    ("Distance", "Odległość"),
    ("Div", "DzielenieCałkowite"),
    ("Division", "DzielenieZResztą"),
    ("Divisors", "LiczbaDzielników"),
    ("DivisorsList", "ListaDzielników"),
    ("DivisorsSum", "SumaDzielników"),
    ("Dodecahedron", "Dwunastościan"),
    ("Dot", "IloczynSkalarny"),
    ("DotPlot", "WykresPunktowy"),
    ("DynamicCoordinates", "WspółrzędneDynamiczne"),
    ("Eccentricity", "Mimośród"),
    ("Eigenvalues", "WartościWłasne"),
    ("Eigenvectors", "WektoryWłasne"),
    ("Eliminate", "Eliminuj"),
    ("Ellipse", "Elipsa"),
    ("Ends", "Koniec"),
    ("Envelope", "Obwiednia"),
    ("Erlang", "RozkładErlanga"),
    ("Evaluate", "Oszacuj"),
    ("Excentricity", "MimośródLiniowy"),
    ("Execute", "Wykonaj"),
    ("Expand", "Rozwinięcie"),
    ("Exponential", "RozkładWykładniczy"),
    ("ExportImage", "EksportujObraz"),
    ("ExtendedGCD", "RozszerzonyNWD"),
    ("Extremum", "Ekstremum"),
    ("FDistribution", "RozkładF"),
    ("Factor", "RozkładNaCzynniki"),
    ("Factors", "Czynniki"),
    ("FillCells", "WypełnijKomórki"),
    ("FillColumn", "WypełnijKolumnę"),
    ("FillRow", "WypełnijWiersz"),
    ("First", "Pierwszy"),
    ("FirstAxis", "OśWielka"),
    ("FirstAxisLength", "DługośćPółosiWielkiej"),
    ("Fit", "Regresja"),
    ("FitExp", "RegresjaWykładnicza"),
    ("FitGrowth", "RegresjaWzrostuWykładniczego"),
    ("FitImplicit", "RegresjaKrzywejNiejawnej"),
    ("FitLineX", "RegresjaX"),
    ("FitLineY", "RegresjaY"),
    ("FitLog", "RegresjaLogarytmiczna"),
    ("FitLogistic", "RegresjaLogistyczna"),
    ("FitPoly", "RegresjaWielomianowa"),
    ("FitPow", "RegresjaPotęgowa"),
    ("FitSin", "RegresjaSinusoidalna"),
    ("Flatten", "WyrównajListę"),
    ("Focus", "Ogniskowa"),
    ("FractionText", "UłamekJakoTekst"),
    ("Frequency", "Częstość"),
    ("FrequencyPolygon", "WielokątCzęstości"),
    ("FrequencyTable", "TablicaCzęstości"),
    ("FromBase", "ZSystemuLiczenia"),
    ("Function", "Funkcja"),
    ("FutureValue", "PrzyszłaWartość"),
    ("GCD", "NWD"),
    ("Gamma", "RozkładGamma"),
    ("GeometricMean", "ŚredniaGeometryczna"),
    ("GetTime", "GodzinaIData"),
    ("GroebnerDegRevLex", "BazaGroebneraStopniowoOdwrotnieLeks"),
    ("GroebnerLex", "BazaGroebneraLeks"),
    ("GroebnerLexDeg", "BazaGroebneraStopniowoLeks"),
    ("HarmonicMean", "ŚredniaHarmoniczna"),
    ("Height", "Wysokość"),
    ("HideLayer", "UkryjWarstwę"),
    ("HistogramRight", "HistogramPrawy"),
    ("HyperGeometric", "RozkładHiperGeometryczny"),
    ("Hyperbola", "Hiperbola"),
    ("IFactor", "RozkładWielomianuNiewymierny"),
    ("Icosahedron", "Dwudziestościan"),
    ("Identity", "MacierzJednostkowa"),
    ("If", "Jeżeli"),
    ("ImplicitCurve", "KrzywaUwikłana"),
    ("ImplicitDerivative", "PochodnaFunkcjiUwikłanej"),
    ("Incircle", "OkrągWpisany"),
    ("IndexOf", "Pozycja"),
    ("Insert", "Wstaw"),
    ("Integral", "Całka"),
    ("IntegralBetween", "CałkaPomiędzy"),
    ("IntegralSymbolic", "CałkaNieoznaczona"),
    ("InteriorAngles", "KątyWewnętrzne"),
    ("Intersect", "Przecięcie"),
    ("IntersectConic", "PrzecięcieStożkowych"),
    ("IntersectPath", "PrzecięcieŚcieżek"),
    ("Intersection", "CzęśćWspólna"),
    ("InverseBeta", "OdwrotnyBeta"),
    ("InverseBinomial", "OdwrotnyDwumianowy"),
    (
        "InverseBinomialMinimumTrials",
        "OdwrotnyDwumianowyMinimumPrób",
    ),
    ("InverseCauchy", "OdwrotnyCauchy"),
    ("InverseChiSquared", "OdwrotnyChiKwadrat"),
    ("InverseExponential", "OdwrotnyWykładniczy"),
    ("InverseFDistribution", "OdwrotnyF"),
    ("InverseGamma", "OdwrotnyGamma"),
    ("InverseHyperGeometric", "OdwrotnyHiperGeometryczny"),
    ("InverseLaplace", "OdwrotnaLaplace"),
    ("InverseLogNormal", "OdwrotnyLogarytmicznoNormalny"),
    ("InverseLogistic", "OdwrotnyLogistyczny"),
    ("InverseNormal", "OdwrotnyNormalny"),
    ("InversePascal", "OdwrotnyPascala"),
    ("InversePoisson", "OdwrotnyPoissona"),
    ("InverseTDistribution", "OdwrotnyT"),
    ("InverseWeibull", "OdwrotnyWeibulla"),
    ("InverseZipf", "OdwrotnyZipfa"),
    ("Invert", "Odwrotność"),
    ("IsFactored", "CzyRozłożonyNaCzyniki"),
    ("IsInRegion", "JestWObszarze"),
    ("IsInteger", "CzyCałkowita"),
    ("IsPrime", "CzyLiczbaPierwsza"),
    ("IsTangent", "JestStyczną"),
    ("IsVertexForm", "CzyPostaćKanoniczna"),
    ("Iteration", "Iteracja"),
    ("IterationList", "ListaIteracji"),
    ("Join", "PołączListy"),
    ("JordanDiagonalization", "DiagonalizacjaJordana"),
    ("KeepIf", "TrzymajJeżeli"),
    ("LCM", "NWW"),
    ("LUDecomposition", "RozkładLU"),
    ("LaTeX", "FormułaTekstowa"),
    ("Last", "Ostatni"),
    ("LeftSide", "LewaStrona"),
    ("LeftSum", "SumaLewa"),
    ("Length", "Długość"),
    ("LetterToUnicode", "LiteraNaUnikod"),
    ("Limit", "Granica"),
    ("LimitAbove", "GranicaPrawostronna"),
    ("LimitBelow", "GranicaLewostronna"),
    ("Line", "Prosta"),
    ("LineBisector", "SymetralnaOdcinka"),
    ("LineGraph", "WykresLiniowy"),
    ("Locus", "MiejsceGeometryczne"),
    ("LocusEquation", "RównanieMiejscaGeometrycznego"),
    ("LogNormal", "RozkladLogarytmicznoNormalny"),
    ("Logistic", "RozkładLogistyczny"),
    ("LowerSum", "SumaDolna"),
    ("MAD", "ŚrednieOdchylenieBezwzględne"),
    ("MatrixRank", "RządMacierzy"),
    ("Maximize", "Maksymalizuj"),
    ("Mean", "Średnia"),
    ("MeanX", "ŚredniaX"),
    ("MeanY", "ŚredniaY"),
    ("Median", "Mediana"),
    ("Midpoint", "PunktŚrodkowy"),
    ("MinimalPolynomial", "WielomianMinimalny"),
    ("Minimize", "Minimalizuj"),
    ("MinimumSpanningTree", "MinimalneDrzewoRozpinające"),
    ("Mirror", "Symetria"),
    ("MixedNumber", "UłamekWłaściwy"),
    ("Mod", "ResztaDzielenia"),
    ("Mode", "Moda"),
    ("ModularExponent", "PotęgaModulo"),
    ("NDerivative", "NPochodna"),
    ("NIntegral", "NCałka"),
    ("NInvert", "NOdwrotność"),
    ("NSolutions", "NRozwiązania"),
    ("NSolve", "NRozwiąż"),
    ("NSolveODE", "NRozwiążRPN"),
    ("Name", "Nazwa"),
    ("Net", "SiatkaWielościanu"),
    ("NextPrime", "NastępnaLiczbaPierwsza"),
    ("Normal", "RozkładNormalny"),
    ("NormalQuantilePlot", "WykresNormalnyKwantylowy"),
    ("Normalize", "Normalizuj"),
    ("Numerator", "Licznik"),
    ("Numeric", "WartośćLiczbowa"),
    ("Object", "Obiekt"),
    ("Octahedron", "Ośmiościan"),
    ("Ordinal", "LiczebnikPorządkowy"),
    ("OrdinalRank", "RządPorządkowy"),
    ("OrthogonalLine", "Prostopadła"),
    ("OrthogonalPlane", "PłaszczyznaProstopadła"),
    ("OrthogonalVector", "WektorProstopadły"),
    ("OsculatingCircle", "OkrągStyczny"),
    ("PMCC", "WspółczynnikKorelacji"),
    ("Pan", "PrzesuńWidokGrafiki"),
    ("Parameter", "Parametr"),
    ("ParametricDerivative", "PochodnaParametryczna"),
    ("ParseToFunction", "InterpretujJakoFunkcję"),
    ("ParseToNumber", "InterpretujJakoLiczbę"),
    ("PartialFractions", "UłamkiProste"),
    ("Pascal", "RozkładPascala"),
    ("PathParameter", "ParametrKrzywej"),
    ("Payment", "Rata"),
    ("Percentile", "Percentyl"),
    ("Perimeter", "Obwód"),
    ("Periods", "Okresy"),
    ("PieChart", "WykresKołowy"),
    ("Plane", "Płaszczyzna"),
    ("PlaneBisector", "PłaszczyznaSymetralna"),
    ("PlaySound", "ZagrajDźwięk"),
    ("PlotSolve", "RozwiążGraficznie"),
    ("Point", "Punkt"),
    ("PointIn", "PunktWewnętrzny"),
    ("PointList", "ListaPunktów"),
    ("Poisson", "RozkładPoissona"),
    ("Polar", "Biegunowa"),
    ("PolyLine", "Łamana"),
    ("Polygon", "Wielokąt"),
    ("Polynomial", "Wielomian"),
    ("PresentValue", "WartośćBieżąca"),
    ("PreviousPrime", "PoprzedniaLiczbaPierwsza"),
    ("PrimeFactors", "CzynnikiPierwsze"),
    ("Prism", "Graniastosłup"),
    ("Product", "IloczynElementów"),
    ("Prove", "Udowodnij"),
    ("ProveDetails", "UdowodnijSzczegółowo"),
    ("Pyramid", "Ostrosłup"),
    ("Q1", "Kwartyl1"),
    ("Q3", "Kwartyl3"),
    ("QRDecomposition", "RozkładQR"),
    ("QuadricSide", "PowierzchniaBoczna"),
    ("RSquare", "RKwadrat"),
    ("Radius", "Promień"),
    ("Random", "LosowaCałkowita"),
    ("RandomBinomial", "LosowaDwumianowy"),
    ("RandomDiscrete", "LosowyWybórDyskretny"),
    ("RandomElement", "ElementLosowy"),
    ("RandomNormal", "LosowaNormalny"),
    ("RandomPointIn", "LosowyPunktW"),
    ("RandomPoisson", "LosowaPoisson"),
    ("RandomPolynomial", "LosowyWielomian"),
    ("RandomUniform", "LosowaJednostajny"),
    ("Rate", "Stopa"),
    ("Rationalize", "PostaćWymierna"),
    ("Ray", "Półprosta"),
    ("ReadText", "CzytajTekst"),
    ("RectangleSum", "SumaProstokątna"),
    ("ReducedRowEchelonForm", "PostaćSchodkowaZredukowana"),
    ("Relation", "Relacja"),
    ("RemovableDiscontinuity", "UsuwalnaNieciągłość"),
    ("Remove", "Wyjmij"),
    ("RemoveUndefined", "UsuńNiezdefiniowane"),
    ("Rename", "ZmieńNazwę"),
    ("Repeat", "Powtórz"),
    ("ReplaceAll", "ZamieńWszystko"),
    ("ResidualPlot", "WykresRezydualny"),
    ("Reverse", "OdKońca"),
    ("RightSide", "PrawaStrona"),
    ("RigidPolygon", "WielokątUstalonegoKształtu"),
    ("Root", "Pierwiastek"),
    ("RootList", "ListaPierwiastków"),
    ("RootMeanSquare", "ŚredniaKwadratowa"),
    ("Roots", "Pierwiastki"),
    ("Rotate", "Obrót"),
    ("RotateText", "ObróćTekst"),
    ("Row", "Wiersz"),
    ("RunClickScript", "WykonajSkryptPrzyKliknięciu"),
    ("RunUpdateScript", "WykonajSkryptPrzyZmianie"),
    ("SD", "OdchylenieStandardowe"),
    ("SDX", "OdchylenieStandardoweX"),
    ("SDY", "OdchylenieStandardoweY"),
    ("SVD", "RozkładWgWartościOsobliwych"),
    ("Sample", "Próba"),
    ("SampleSD", "OdchylenieStandardowePróby"),
    ("SampleSDX", "OdchylenieStandardoweXPróby"),
    ("SampleSDY", "OdchylenieStandardoweYPróby"),
    ("SampleVariance", "WariancjaPróby"),
    ("ScientificText", "NotacjaWykładnicza"),
    ("SecondAxis", "OśMała"),
    ("SecondAxisLength", "DługośćPółsiMałej"),
    ("Sector", "WycinekKołowy"),
    ("Segment", "Odcinek"),
    ("SelectObjects", "ZaznaczObiekty"),
    ("SelectedElement", "ZaznaczonyElement"),
    ("SelectedIndex", "ZaznaczonyWskaźnik"),
    ("Semicircle", "Półokrąg"),
    ("Sequence", "Ciąg"),
    ("SetActiveView", "UstawAktywnyWidok"),
    ("SetAxesRatio", "UstawStosunekSkali"),
    ("SetBackgroundColor", "UstawKolorTła"),
    ("SetCaption", "UstawOpis"),
    ("SetColor", "UstawKolor"),
    ("SetConditionToShowObject", "WarunekWyświetlaniaObiektu"),
    ("SetConstructionStep", "UstawKrokKonstrukcji"),
    ("SetCoords", "UstawWspółrzędne"),
    ("SetDecoration", "UstawDekorację"),
    ("SetDynamicColor", "UstawKolorDynamiczny"),
    ("SetFilling", "UstawWypełnienie"),
    ("SetFixed", "UstawOsadzenie"),
    ("SetImage", "WypełnijObrazem"),
    ("SetLabelMode", "UstawTypEtykiety"),
    ("SetLayer", "UstawWarstwę"),
    ("SetLevelOfDetail", "UstawPoziomSzczegółowości"),
    ("SetLineOpacity", "UstawPrzezroczystośćLinii"),
    ("SetLineStyle", "UstawStylLinii"),
    ("SetLineThickness", "UstawGrubośćLinii"),
    ("SetPerspective", "UstawPerspektywę"),
    ("SetPointSize", "UstawRozmiarPunktu"),
    ("SetPointStyle", "UstawStylPunktu"),
    ("SetSeed", "UstawPunktStartowyGeneratoraLosowego"),
    ("SetSpinSpeed", "UstawSzybkośćObrotu"),
    ("SetTooltipMode", "UstawTypPodpowiedzi"),
    ("SetTrace", "UstawŚlad"),
    ("SetValue", "UstawWartość"),
    ("SetViewDirection", "UstawWidokKierunku"),
    ("SetVisibleInView", "UstawCzyWidocznyWWidoku"),
    ("Shear", "PowinowactwoŚcinające"),
    ("ShortestDistance", "NajkrótszaDroga"),
    ("ShowAxes", "PokażOsie"),
    ("ShowGrid", "PokażSiatkę"),
    ("ShowLabel", "PokażEtykietę"),
    ("ShowLayer", "PokażWarstwę"),
    ("Shuffle", "Przetasuj"),
    ("Simplify", "Uprość"),
    ("Slider", "Suwak"),
    ("Slope", "Nachylenie"),
    ("SlopeField", "PoleKierunków"),
    ("SlowPlot", "WykresAnimowany"),
    ("Solutions", "Rozwiązania"),
    ("Solve", "Rozwiąż"),
    ("SolveCubic", "RozwiążSześcienny"),
    ("SolveODE", "RozwiążRównanieRóżniczkoweZwyczajne"),
    ("SolveQuartic", "RozwiążCzwartegoStopnia"),
    ("Sort", "Porządkuj"),
    ("Spearman", "KorelacjaSpearmana"),
    ("Sphere", "Sfera"),
    ("Spline", "KrzywaSklejana"),
    ("Split", "PodzielTekst"),
    ("StartAnimation", "RozpocznijAnimację"),
    ("StartRecord", "RozpocznijRejestrację"),
    ("StemPlot", "DiagramŁodygowoListkowy"),
    ("StepGraph", "WykresSchodkowy"),
    ("StickGraph", "WykresOdcinkowy"),
    ("Stretch", "Rozciągnięcie"),
    ("Substitute", "Podstaw"),
    ("Sum", "SumaElementów"),
    ("SumSquaredErrors", "SumaBłędówKwadratowych"),
    ("SurdText", "NiewymiernaPostać"),
    ("Surface", "Powierzchnia"),
    ("TDistribution", "RozkładT"),
    ("TMean2Estimate", "EstymataŚredniejT2"),
    ("TMeanEstimate", "EstymataŚredniejT"),
    ("TTest", "TestT"),
    ("TTest2", "TestT2"),
    ("TTestPaired", "TestTDlaPróbPowiązanych"),
    ("TableText", "TabelaZTekstem"),
    ("Take", "Weź"),
    ("Tangent", "Styczna"),
    ("TaylorSeries", "SzeregTaylora"),
    ("Tetrahedron", "Czworościan"),
    ("Text", "Tekst"),
    ("TextToUnicode", "TekstNaUnikod"),
    ("Textfield", "PoleTekstowe"),
    ("TiedRank", "RządPorządkowyUśredniony"),
    ("ToBase", "NaSystemLiczenia"),
    ("ToComplex", "WektorJakoLiczbaZespolona"),
    ("ToExponential", "PostaćWykładnicza"),
    ("ToPoint", "ZespolonaJakoPunkt"),
    ("ToPolar", "PostaćBiegunowa"),
    ("ToolImage", "ObrazIkonyNarzędzia"),
    ("Top", "Góra"),
    ("Translate", "Przesunięcie"),
    ("Transpose", "Transpozycja"),
    ("TrapezoidalSum", "SumaTrapezowa"),
    ("TravelingSalesman", "Komiwojażer"),
    ("TriangleCenter", "PunktSpecjalnyTrójkąta"),
    ("TriangleCurve", "KrzywaTrójkątna"),
    ("Triangular", "RozkładTrójkątny"),
    ("TrigCombine", "ZwińTryg"),
    ("TrigExpand", "RozwinięcieTryg"),
    ("TrigSimplify", "UprośćTryg"),
    ("Trilinear", "Trójliniowy"),
    ("TurningPoint", "PunktPrzegięcia"),
    ("Turtle", "Żółw"),
    ("TurtleBack", "ŻółwWstecz"),
    ("TurtleDown", "WłączŚladŻółwia"),
    ("TurtleForward", "ŻółwNaprzód"),
    ("TurtleLeft", "ŻółwWLewo"),
    ("TurtleRight", "ŻółwWPrawo"),
    ("TurtleUp", "WyłączŚladŻółwia"),
    ("Type", "Typ"),
    ("UnicodeToLetter", "UnikodNaLiterę"),
    ("UnicodeToText", "UnikodNaTekst"),
    ("Uniform", "RozkładJednostajny"),
    ("Union", "SumaList"),
    ("Unique", "BezPowtórzeń"),
    ("UnitOrthogonalVector", "WersorProstopadły"),
    ("UnitVector", "Wersor"),
    ("UpdateConstruction", "UaktualnijKonstrukcję"),
    ("UpperSum", "SumaGórna"),
    ("Variance", "Wariancja"),
    ("Vector", "Wektor"),
    ("Vertex", "Wierzchołek"),
    ("VerticalText", "TekstPionowy"),
    ("Volume", "Objętość"),
    ("Voronoi", "DiagramVoronoja"),
    ("Weibull", "RozkładWeibulla"),
    ("ZMean2Estimate", "PrzedziałUfnościRóżnicyŚrednich"),
    ("ZMean2Test", "TestRóżnicyŚrednich"),
    ("ZMeanEstimate", "EstymatorŚredniej"),
    ("ZMeanTest", "TestŚredniej"),
    ("ZProportion2Estimate", "EstymatorRóżnicyProporcjiZ"),
    ("ZProportion2Test", "TestRóżnicyProporcjiZ"),
    ("ZProportionEstimate", "EstymatorProporcji"),
    ("ZProportionTest", "TestProporcji"),
    ("Zip", "ZmiennaNaListę"),
    ("Zipf", "RozkładZipfa"),
    ("ZoomIn", "PrzybliżWidok"),
    ("ZoomOut", "OddalWidok"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn words(script: &str, label: &str, definition: &str, axes: bool) -> String {
        let c = geo_kernel::script::load(script).unwrap();
        description(&c, c.id(label).unwrap(), definition, axes)
    }

    const POINTS: &str = "A = (1, 2)\nB = (4, 2)\nC = (1, 5)\n";

    #[test]
    fn a_point_gives_its_type_label_and_value_with_the_axes() {
        // Point=Punkt; `getNameDescriptionHTML` appends the value directly
        assert_eq!(words(POINTS, "A", "", true), "Punkt A(1, 2)");
        assert_eq!(words(POINTS, "A", "", false), "Punkt A");
        let script = format!("{POINTS}M = Midpoint(A, B)\n");
        assert_eq!(words(&script, "M", "Midpoint(A, B)", false), "Punkt M");
    }

    #[test]
    fn a_dependent_object_says_what_made_it() {
        let script = format!(
            "{POINTS}s = Segment(A, B)\ng = Line(A, C)\nk = Circle(A, B)\nr = Circle(A, 2)\n\
             t1 = Polygon(A, B, C)\nh = PerpendicularLine(C, g)\n"
        );
        // SegmentAB=Odcinek %0, %1
        assert_eq!(
            words(&script, "s", "Segment(A, B)", false),
            "Odcinek s: Odcinek A, B"
        );
        // LineAB=Prosta %0, %1
        assert_eq!(
            words(&script, "g", "Line(A, C)", false),
            "Prosta g: Prosta A, C"
        );
        // CircleThroughAwithCenterB=Okrąg przez %0 o środku %1
        assert_eq!(
            words(&script, "k", "Circle(A, B)", false),
            "Okrąg k: Okrąg przez B o środku A"
        );
        // CircleWithCenterAandRadiusB=Okrąg o środku %0 i promieniu %1
        assert_eq!(
            words(&script, "r", "Circle(A, 2)", false),
            "Okrąg r: Okrąg o środku A i promieniu 2"
        );
        // Triangle=Trójkąt, PolygonA=Wielokąt %0
        assert_eq!(
            words(&script, "t1", "Polygon(A, B, C)", false),
            "Trójkąt t1: Wielokąt A, B, C"
        );
        // LineThroughAPerpendicularToB
        assert_eq!(
            words(&script, "h", "PerpendicularLine(C, g)", false),
            "Prosta h: Prosta przechodząca przez C prostopadła do g"
        );
    }

    #[test]
    fn other_definitions_take_the_polish_names_of_the_commands() {
        let script = format!("{POINTS}v = Vector(A, B)\nn = Length(Vector(A, C)) + 1\n");
        // Vector=Wektor; `AlgoVector` has no sentence of its own
        assert_eq!(
            words(&script, "v", "Vector(A, B)", false),
            "Wektor v: Wektor(A, B)"
        );
        // Length=Długość, Numeric=Liczba
        assert_eq!(
            words(&script, "n", "Length(Vector(A, C)) + 1", false),
            "Liczba n: Długość(Wektor(A, C)) + 1"
        );
        assert_eq!(
            localized_commands("Text(\"Circle(A)\")"),
            "Tekst(\"Circle(A)\")"
        );
    }

    #[test]
    fn a_free_object_and_a_text_have_no_definition() {
        let script = "a = 3\ntext1 = \"hi\"\n";
        assert_eq!(words(script, "a", "", false), "Liczba a");
        assert_eq!(words(script, "text1", "", false), "Tekst text1");
    }

    #[test]
    fn the_label_takes_a_colour_that_reads_on_white() {
        // dark enough already
        assert_eq!(algebra_color([0, 0, 255]), [0, 0, 255]);
        assert_eq!(algebra_color([77, 77, 255]), [77, 77, 255]);
        // yellow is darkened
        let [r, g, b] = algebra_color([255, 255, 0]);
        assert!(r < 255 && r == g && b == 0);
        // white turns grey, the same step for every channel
        let [r, g, b] = algebra_color([255, 255, 255]);
        assert!(r < 255 && r == g && g == b);
    }

    #[test]
    fn the_table_of_commands_is_sorted_for_its_search() {
        assert!(COMMANDS_PL.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
