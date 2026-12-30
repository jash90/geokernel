// The options, their values and their places in a file follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/options/OptionsEuclidianD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/options/OptionsAdvancedD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/options/OptionsAlgebraD.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianView.java
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLHandler.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The options of a document and of the program: what the options dialog
//! offers, the values of each option and its place in a file.

use crate::defaults;
use crate::interact::ViewTransform;
use crate::properties::{EditError, Field, Input};
pub use geo_import::options::Options;
use geo_import::options::Section;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Document,
    Graphics,
    AxisX,
    AxisY,
    Grid,
    Algebra,
    Spreadsheet,
    Layout,
    Program,
    Defaults,
}

impl Page {
    pub const ALL: [Self; 10] = [
        Self::Document,
        Self::Graphics,
        Self::AxisX,
        Self::AxisY,
        Self::Grid,
        Self::Algebra,
        Self::Spreadsheet,
        Self::Layout,
        Self::Program,
        Self::Defaults,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Document => "Dokument",
            Self::Graphics => "Grafika",
            Self::AxisX => "Oś X",
            Self::AxisY => "Oś Y",
            Self::Grid => "Siatka",
            Self::Algebra => "Algebra",
            Self::Spreadsheet => "Arkusz",
            Self::Layout => "Układ",
            Self::Program => "Program",
            Self::Defaults => "Style domyślne",
        }
    }
}

/// The options dialog, while it is open.
pub struct Dialog {
    pub page: Page,
    /// The graphics view whose options are shown; the active one at first.
    pub view: Option<crate::views::ViewId>,
    /// The default style shown.
    pub kind: i32,
    pub draft: Option<(Key, String)>,
    pub error: Option<EditError>,
    /// What the last action did.
    pub notice: Option<String>,
}

impl Default for Dialog {
    fn default() -> Self {
        Self {
            page: Page::default(),
            view: None,
            kind: defaults::POINT_FREE,
            draft: None,
            error: None,
            notice: None,
        }
    }
}

/// One input of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A border of the view, see `App::view_borders`.
    Border(usize),
    /// The ratio `yscale : xscale` of the view.
    Ratio,
    Default(i32, Field),
    Option(Opt),
    Bar(crate::window::Bar),
}

/// Where a file keeps an option.
enum Place {
    /// One attribute, its values as the dialog has them.
    Plain(Section, &'static str, Option<usize>, &'static str),
    /// One attribute whose values are codes; the dialog counts them.
    Coded(
        Section,
        &'static str,
        Option<usize>,
        &'static str,
        &'static [&'static str],
    ),
    /// A color tag of the view.
    Color(&'static str),
    /// A bit of a number attribute of the view.
    Bit(&'static str, &'static str, i32),
    /// More than one attribute (see `value` and `set`).
    Own,
}

macro_rules! options {
    ($($name:ident, $page:ident, $label:literal, $input:expr, $place:expr, $default:literal;)*) => {
        #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
        pub enum Opt { $($name,)* }

        impl Opt {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            pub fn page(self) -> Page {
                match self { $(Self::$name => Page::$page,)* }
            }

            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $label,)* }
            }

            pub fn input(self) -> Input {
                match self { $(Self::$name => $input,)* }
            }

            fn place(self) -> Place {
                match self { $(Self::$name => $place,)* }
            }

            /// The value of an option a file says nothing about.
            pub fn default(self) -> &'static str {
                match self { $(Self::$name => $default,)* }
            }
        }
    };
}

use Input::{Check, Choice, Integer, Number, Text};
use Place::{Bit, Coded, Own, Plain};
use Section::{Algebra, Gui, Kernel, Spreadsheet, View};

const ROUNDINGS: &[&str] = &[
    "0 miejsc po przecinku",
    "1 miejsce po przecinku",
    "2 miejsca po przecinku",
    "3 miejsca po przecinku",
    "4 miejsca po przecinku",
    "5 miejsc po przecinku",
    "10 miejsc po przecinku",
    "13 miejsc po przecinku",
    "15 miejsc po przecinku",
    "3 cyfry znaczące",
    "5 cyfr znaczących",
    "10 cyfr znaczących",
    "15 cyfr znaczących",
];

/// The decimals of the first choices and the significant figures of the
/// others.
const ROUNDING_DIGITS: [u32; 13] = [0, 1, 2, 3, 4, 5, 10, 13, 15, 3, 5, 10, 15];
const ROUNDING_FIGURES: usize = 9;

const TICKS: Input = Choice(&["Główne i pośrednie", "Główne", "Brak"]);
/// `EuclidianStyleConstants.TOOLTIPS_*` in the order of the dialog.
const TIPS: &[&str] = &["1", "0", "2"];
const COUNT: &[&str] = &["0", "1", "2", "3", "4"];
const LINES: &[&str] = &["0", "15", "10", "20", "30"];
const FONTS: &[&str] = &["12", "14", "16", "18", "20", "24", "28", "32", "48"];

// The order follows the panels of OptionsDialogD.
options! {
    Rounding, Document, "Zaokrąglanie", Choice(ROUNDINGS), Own, "2";
    Labeling, Document, "Etykiety nowych obiektów",
        Choice(&["Automatycznie", "Wszystkie nowe obiekty", "Bez nowych obiektów", "Tylko nowe punkty", "Według stylów domyślnych"]),
        Plain(Gui, "labelingStyle", None, "val"), "0";
    FontSize, Document, "Rozmiar czcionki", Choice(FONTS),
        Coded(Gui, "font", None, "size", FONTS), "2";
    PointCapturing, Document, "Przyciąganie punktów",
        Choice(&["Wyłączone", "Do siatki", "Tylko punkty siatki", "Automatycznie"]),
        Plain(View, "evSettings", None, "pointCapturing"), "3";
    AngleUnit, Document, "Jednostka kąta", Choice(&["Stopnie", "Radiany", "Stopnie, minuty, sekundy"]),
        Coded(Kernel, "angleUnit", None, "val", &["degree", "radiant", "degreesMinutesSeconds"]), "0";
    RightAngle, Document, "Znak kąta prostego", Choice(&["Brak", "Kwadrat", "Kropka", "Narożnik"]),
        Plain(View, "evSettings", None, "rightAngleStyle"), "1";
    Coordinates, Document, "Współrzędne", Choice(&["A = (x, y)", "A(x | y)", "A: (x, y)"]),
        Plain(Kernel, "coordStyle", None, "val"), "0";
    Continuity, Document, "Ciągłość", Check, Plain(Kernel, "continuous", None, "val"), "false";
    PathParameters, Document, "Używaj parametrów ścieżek i obszarów", Check,
        Plain(Kernel, "usePathAndRegionParameters", None, "val"), "true";

    AxesRatio, Graphics, "Zablokowany stosunek osi (x : y)", Text,
        Plain(View, "evSettings", None, "lockedAxesRatio"), "";
    AxesColor, Graphics, "Kolor osi", Input::Color, Place::Color("axesColor"), "#1C1C1F";
    AxesLine, Graphics, "Styl osi",
        Choice(&["Bez strzałek", "Strzałka", "Pełna strzałka", "Dwie strzałki", "Dwie pełne strzałki"]), Own, "1";
    AxesBold, Graphics, "Pogrubione osie", Check, Bit("lineStyle", "axes", 2), "false";
    LabelSerif, Graphics, "Etykiety osi: szeryfowe", Check, Plain(View, "labelStyle", None, "serif"), "false";
    LabelBold, Graphics, "Etykiety osi: pogrubione", Check, Bit("labelStyle", "axes", 1), "false";
    LabelItalic, Graphics, "Etykiety osi: kursywa", Check, Bit("labelStyle", "axes", 2), "false";
    Background, Graphics, "Kolor tła", Input::Color, Place::Color("bgColor"), "#FFFFFF";

    XShow, AxisX, "Pokaż oś X", Check, Plain(View, "axis", Some(0), "show"), "true";
    XNumbers, AxisX, "Pokaż liczby", Check, Plain(View, "axis", Some(0), "showNumbers"), "true";
    XPositive, AxisX, "Tylko dodatni kierunek", Check, Plain(View, "axis", Some(0), "positiveAxis"), "false";
    XSelectable, AxisX, "Zezwalaj na wybieranie", Check, Plain(View, "axis", Some(0), "selectionAllowed"), "true";
    XDistance, AxisX, "Odległość (puste: automatycznie)", Text, Own, "";
    XTicks, AxisX, "Znaczniki", TICKS, Plain(View, "axis", Some(0), "tickStyle"), "1";
    XLabel, AxisX, "Etykieta", Text, Plain(View, "axis", Some(0), "label"), "";
    XUnit, AxisX, "Jednostka", Text, Plain(View, "axis", Some(0), "unitLabel"), "";
    XCross, AxisX, "Przecięcie w", Number(-1e9, 1e9), Own, "0";
    XStick, AxisX, "Trzymaj się krawędzi", Check, Own, "false";

    YShow, AxisY, "Pokaż oś Y", Check, Plain(View, "axis", Some(1), "show"), "true";
    YNumbers, AxisY, "Pokaż liczby", Check, Plain(View, "axis", Some(1), "showNumbers"), "true";
    YPositive, AxisY, "Tylko dodatni kierunek", Check, Plain(View, "axis", Some(1), "positiveAxis"), "false";
    YSelectable, AxisY, "Zezwalaj na wybieranie", Check, Plain(View, "axis", Some(1), "selectionAllowed"), "true";
    YDistance, AxisY, "Odległość (puste: automatycznie)", Text, Own, "";
    YTicks, AxisY, "Znaczniki", TICKS, Plain(View, "axis", Some(1), "tickStyle"), "1";
    YLabel, AxisY, "Etykieta", Text, Plain(View, "axis", Some(1), "label"), "";
    YUnit, AxisY, "Jednostka", Text, Plain(View, "axis", Some(1), "unitLabel"), "";
    YCross, AxisY, "Przecięcie w", Number(-1e9, 1e9), Own, "0";
    YStick, AxisY, "Trzymaj się krawędzi", Check, Own, "false";

    GridType, Grid, "Rodzaj siatki",
        Choice(&["Główna", "Izometryczna", "Biegunowa", "Główna i pośrednia", "Kropki"]),
        Coded(View, "evSettings", None, "gridType", COUNT), "3";
    GridX, Grid, "Odległość x lub r (puste: automatycznie)", Text, Own, "";
    GridY, Grid, "Odległość y (puste: automatycznie)", Text, Own, "";
    GridAngle, Grid, "Odległość θ (°)", Number(0.5, 180.0), Own, "30";
    GridLine, Grid, "Styl linii", Choice(&["Ciągła", "Długie kreski", "Krótkie kreski", "Kropki", "Kreski i kropki"]),
        Coded(View, "lineStyle", None, "grid", LINES), "0";
    GridColor, Grid, "Kolor", Input::Color, Place::Color("gridColor"), "#B4B3BA";
    GridBold, Grid, "Pogrubienie", Check, Plain(View, "evSettings", None, "gridIsBold"), "false";

    AlgebraSort, Algebra, "Sortuj według", Choice(&["Zależności", "Rodzaju obiektu", "Warstwy", "Kolejności konstrukcji"]),
        Plain(Algebra, "mode", None, "val"), "3";
    AlgebraStyle, Algebra, "Opisy", Choice(&["Wartość", "Opis", "Definicja", "Definicja i wartość"]),
        Plain(Kernel, "algebraStyle", None, "val"), "3";
    Auxiliary, Algebra, "Pokaż obiekty pomocnicze", Check, Plain(Algebra, "auxiliary", None, "show"), "false";

    SpreadsheetStyle, Spreadsheet, "Opisy w arkuszu", Choice(&["Wartość", "Opis", "Definicja"]),
        Plain(Kernel, "algebraStyle", None, "spreadsheet"), "0";
    SheetFormulaBar, Spreadsheet, "Pokaż pasek formuły", Check, Plain(Spreadsheet, "layout", None, "showFormulaBar"), "false";
    SheetAutocomplete, Spreadsheet, "Uzupełniaj nazwy poleceń", Check, Plain(Spreadsheet, "layout", None, "autoComplete"), "false";
    SheetGrid, Spreadsheet, "Pokaż linie siatki", Check, Plain(Spreadsheet, "layout", None, "showGrid"), "true";
    SheetColumns, Spreadsheet, "Pokaż nagłówki kolumn", Check, Plain(Spreadsheet, "layout", None, "showColumnHeader"), "true";
    SheetRows, Spreadsheet, "Pokaż nagłówki wierszy", Check, Plain(Spreadsheet, "layout", None, "showRowHeader"), "true";
    SheetVerticalBar, Spreadsheet, "Pionowy pasek przewijania", Check,
        Plain(Spreadsheet, "layout", None, "showVScrollBar"), "true";
    SheetHorizontalBar, Spreadsheet, "Poziomy pasek przewijania", Check,
        Plain(Spreadsheet, "layout", None, "showHScrollBar"), "true";
    SheetSpecialEditor, Spreadsheet, "Przyciski i pola wyboru w komórkach", Check, Plain(Spreadsheet, "layout", None, "allowSpecialEditor"), "false";
    SheetTooltips, Spreadsheet, "Pokaż podpowiedzi komórek", Check, Plain(Spreadsheet, "layout", None, "allowToolTips"), "true";
    SheetEquals, Spreadsheet, "Wymagaj znaku = przed formułą", Check, Plain(Spreadsheet, "layout", None, "equalsRequired"), "false";

    TitleBar, Layout, "Pokaż paski tytułu", Check, Own, "true";
    StyleBar, Layout, "Zezwalaj na pasek stylu", Check, Own, "true";
    IgnoreDocument, Layout, "Ignoruj układ dokumentu", Check, Own, "false";

    MouseCoordinates, Program, "Pokaż współrzędne wskaźnika", Check,
        Plain(View, "evSettings", None, "allowShowMouseCoords"), "false";
    Tooltips, Program, "Podpowiedzi", Choice(&["Włączone", "Automatycznie", "Wyłączone"]),
        Coded(View, "evSettings", None, "allowToolTips", TIPS), "1";
    TooltipTimeout, Program, "Czas podpowiedzi (s)", Choice(TIMEOUT_NAMES),
        Coded(Gui, "tooltipSettings", None, "timeout", TIMEOUTS), "7";
    GuiFontSize, Program, "Rozmiar czcionki interfejsu", Choice(GUI_FONT_NAMES),
        Coded(Gui, "menuFont", None, "size", GUI_FONTS), "0";
    LocalizedDigits, Program, "Cyfry w zapisie języka", Check,
        Plain(Kernel, "localization", None, "digits"), "false";
    LocalizedLabels, Program, "Etykiety w zapisie języka", Check,
        Plain(Kernel, "localization", None, "labels"), "true";
    KeyboardLanguage, Program, "Klawiatura ekranowa: język", Choice(KEYBOARD_NAMES), Own, "0";
    KeyboardWidth, Program, "Klawiatura ekranowa: szerokość", Integer(1, 10_000), Own, "400";
    KeyboardHeight, Program, "Klawiatura ekranowa: wysokość", Integer(1, 10_000), Own, "235";
    KeyboardOpacity, Program, "Klawiatura ekranowa: krycie", Number(0.25, 1.0), Own, "0.7";
    KeyboardShow, Program, "Klawiatura ekranowa: pokazuj automatycznie", Check, Own, "false";
}

/// `KeyboardSettings.supportedLocales`, after the default one.
const KEYBOARDS: [&str; 22] = [
    "ar", "hr", "sr", "sl", "cs", "da", "enGB", "fr", "de", "el", "fi", "he", "hi", "hu", "ko",
    "mk", "no", "fa", "ru", "sk", "es", "yi",
];
const KEYBOARD_NAMES: &[&str] = &[
    "Domyślny",
    "arabski",
    "chorwacki",
    "serbski",
    "słoweński",
    "czeski",
    "duński",
    "angielski (Wielka Brytania)",
    "francuski",
    "niemiecki",
    "grecki",
    "fiński",
    "hebrajski",
    "hindi",
    "węgierski",
    "koreański",
    "macedoński",
    "norweski",
    "perski",
    "rosyjski",
    "słowacki",
    "hiszpański",
    "jidysz",
];

pub const TIMEOUTS: &[&str] = &["1", "3", "5", "10", "20", "30", "60", "0"];
const TIMEOUT_NAMES: &[&str] = &["1", "3", "5", "10", "20", "30", "60", "bez końca"];
pub const GUI_FONTS: &[&str] = &["-1", "12", "14", "16", "18", "20", "24", "28", "32", "48"];
const GUI_FONT_NAMES: &[&str] = &[
    "Domyślny",
    "12",
    "14",
    "16",
    "18",
    "20",
    "24",
    "28",
    "32",
    "48",
];

/// The widest text an option may have.
pub const MAX_TEXT: usize = 2048;

impl Opt {
    /// Whether the option belongs to the program: the reference keeps it in
    /// its preferences and writes it to no document.
    pub fn is_of_program(self) -> bool {
        matches!(self.page(), Page::Program | Page::Layout)
    }

    /// Takes the option of the program out of `options`.
    pub fn remove(self, options: &mut Options) {
        if let Plain(section, tag, id, key) | Coded(section, tag, id, key, _) = self.place() {
            options.set(section, tag, id, key, None);
        } else if let Some((section, tag, key)) = self.shared() {
            options.set(section, tag, None, key, None);
        }
    }

    /// The place of an option in a tag of the program that is read from its
    /// first attribute to the first it cannot read.
    fn shared(self) -> Option<(Section, &'static str, &'static str)> {
        use Opt::*;
        let keyboard = (Section::Keyboard, "keyboard");
        let ((section, tag), key) = match self {
            IgnoreDocument => ((Gui, "settings"), "ignoreDocument"),
            TitleBar => ((Gui, "settings"), "showTitleBar"),
            StyleBar => ((Gui, "settings"), "allowStyleBar"),
            KeyboardWidth => (keyboard, "width"),
            KeyboardHeight => (keyboard, "height"),
            KeyboardOpacity => (keyboard, "opacity"),
            KeyboardShow => (keyboard, "show"),
            KeyboardLanguage => (keyboard, "language"),
            _ => return None,
        };
        Some((section, tag, key))
    }

    /// The options of a shared tag that have to be there before this one is.
    fn before(self) -> &'static [Opt] {
        use Opt::*;
        match self {
            TitleBar => &[IgnoreDocument],
            StyleBar => &[IgnoreDocument, TitleBar],
            KeyboardHeight => &[KeyboardWidth],
            KeyboardOpacity => &[KeyboardWidth, KeyboardHeight],
            KeyboardShow | KeyboardLanguage => &[KeyboardWidth, KeyboardHeight, KeyboardOpacity],
            _ => &[],
        }
    }

    fn read_shared(self, options: &Options) -> Option<String> {
        use Opt::*;
        let (section, tag, key) = self.shared()?;
        let value = options.get(section, tag, None, key)?;
        let value = match self {
            KeyboardWidth | KeyboardHeight => value.parse::<i32>().ok()?.to_string(),
            KeyboardOpacity => number(value)?.to_string(),
            KeyboardShow => value.eq_ignore_ascii_case("true").to_string(),
            KeyboardLanguage => {
                (KEYBOARDS.iter().position(|known| *known == value)? + 1).to_string()
            }
            _ => (value != "false").to_string(),
        };
        let readable = self
            .before()
            .iter()
            .all(|option| option.read_shared(options).is_some());
        readable.then_some(value)
    }

    fn set_shared(self, options: &mut Options, raw: &str) -> bool {
        let Some((section, tag, key)) = self.shared() else {
            return false;
        };
        for option in self.before() {
            if option.read_shared(options).is_none() {
                if let Some((section, tag, key)) = option.shared() {
                    options.set(section, tag, None, key, Some(option.default().into()));
                }
            }
        }
        let value = match self {
            Opt::KeyboardLanguage => match raw.parse::<usize>() {
                Ok(0) => None,
                Ok(at) => KEYBOARDS.get(at - 1).map(|code| (*code).to_owned()),
                Err(_) => return false,
            },
            Opt::KeyboardOpacity => number(raw).map(|value| value.to_string()),
            _ => Some(raw.to_owned()),
        };
        options.set(section, tag, None, key, value)
    }

    fn axis(self) -> Option<usize> {
        use Opt::*;
        match self {
            XDistance | XCross | XStick => Some(0),
            YDistance | YCross | YStick => Some(1),
            _ => None,
        }
    }

    /// The size in points of an option of sizes (`Opt::FontSize`).
    pub fn size(self, options: &Options) -> u8 {
        FONTS
            .get(self.code(options))
            .and_then(|size| size.parse().ok())
            .unwrap_or(16)
    }

    /// Whether `options` say what the option is.
    pub fn is_set(self, options: &Options) -> bool {
        self.read(options).is_some()
    }

    /// The value of the option as the dialog shows it.
    pub fn value(self, options: &Options) -> String {
        self.read(options)
            .unwrap_or_else(|| self.default().to_owned())
    }

    pub fn is_on(self, options: &Options) -> bool {
        match self.place() {
            Plain(Spreadsheet, tag, None, key) => options
                .section(Spreadsheet)
                .tag(tag, None)
                .map_or(self.default() == "true", |layout| {
                    layout.get(key) == Some("true")
                }),
            Plain(section, tag, id, key) => options
                .get(section, tag, id, key)
                .map_or(self.default() == "true", |value| value == "true"),
            _ => self.value(options) == "true",
        }
    }

    pub fn code(self, options: &Options) -> usize {
        match self.place() {
            Plain(section, tag, id, key) => options.get(section, tag, id, key),
            _ => return self.value(options).parse().unwrap_or(0),
        }
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| self.default().parse().unwrap_or(0))
    }

    pub fn color(self, options: &Options) -> [u8; 3] {
        let Place::Color(tag) = self.place() else {
            return [0; 3];
        };
        let channel = |key| options.get(View, tag, None, key)?.parse::<u8>().ok();
        (|| Some([channel("r")?, channel("g")?, channel("b")?]))()
            .or_else(|| defaults::hex(self.default()))
            .unwrap_or_default()
    }

    fn read(self, options: &Options) -> Option<String> {
        use Opt::*;
        let attribute = |tag, id, key| options.get(View, tag, id, key);
        let number = |tag, id, key| attribute(tag, id, key)?.parse::<f64>().ok();
        match self.place() {
            Plain(Spreadsheet, tag, None, key) => Some(
                (options.section(Spreadsheet).tag(tag, None)?.get(key) == Some("true")).to_string(),
            ),
            Plain(section, tag, id, key) => {
                let value = options.get(section, tag, id, key)?;
                match self.input() {
                    Choice(choices) => value
                        .parse::<usize>()
                        .ok()
                        .filter(|&i| i < choices.len())
                        .map(|i| i.to_string()),
                    Check => Some((value == "true").to_string()),
                    _ => Some(value.to_owned()),
                }
            }
            Coded(section, tag, id, key, codes) => {
                let value = options.get(section, tag, id, key)?;
                let at = match self {
                    TooltipTimeout => timeout(value),
                    GuiFontSize => gui_font(value)?,
                    _ => codes.iter().position(|code| *code == value)?,
                };
                Some(at.to_string())
            }
            Place::Color(_) => self.color_is_set(options).then(|| {
                let [r, g, b] = self.color(options);
                format!("#{r:02X}{g:02X}{b:02X}")
            }),
            Bit(tag, key, bit) => {
                let bits = attribute(tag, None, key)?.parse::<i32>().ok()?;
                Some((bits & bit != 0).to_string())
            }
            Own => match self {
                Rounding => {
                    let digits = |tag| options.get(Kernel, tag, None, "val")?.parse::<u32>().ok();
                    let at = match (digits("significantfigures"), digits("decimals")) {
                        (Some(figures), _) => {
                            ROUNDING_DIGITS[ROUNDING_FIGURES..]
                                .iter()
                                .position(|&n| n == figures)?
                                + ROUNDING_FIGURES
                        }
                        (None, Some(decimals)) => ROUNDING_DIGITS[..ROUNDING_FIGURES]
                            .iter()
                            .position(|&n| n == decimals)?,
                        (None, None) => return None,
                    };
                    Some(at.to_string())
                }
                AxesLine => {
                    let style = attribute("lineStyle", None, "axes")?.parse::<i32>().ok()? & !2;
                    AXES_LINES
                        .iter()
                        .position(|&line| line == style)
                        .map(|at| at.to_string())
                }
                XDistance | YDistance => {
                    let distance = attribute("axis", self.axis(), "tickDistance")?;
                    Some(
                        attribute("axis", self.axis(), "tickExpression")
                            .unwrap_or(distance)
                            .to_owned(),
                    )
                }
                XCross | YCross => number("axis", self.axis(), "axisCross").map(|v| v.to_string()),
                XStick | YStick => attribute("axis", self.axis(), "axisCrossEdge")
                    .map(|v| (v == "true").to_string()),
                GridX => number("grid", None, "distX").map(|v| v.to_string()),
                GridY => number("grid", None, "distY").map(|v| v.to_string()),
                GridAngle => number("grid", None, "distTheta")
                    .map(|v| ((v.to_degrees() * 1e6).round() / 1e6).to_string()),
                _ => self.read_shared(options),
            },
        }
    }

    fn color_is_set(self, options: &Options) -> bool {
        let Place::Color(tag) = self.place() else {
            return false;
        };
        ["r", "g", "b"].iter().all(|key| {
            options
                .get(View, tag, None, key)
                .is_some_and(|value| value.parse::<u8>().is_ok())
        })
    }

    /// Changes the option to the value `raw` of the dialog. The answer is
    /// whether the option can have it; nothing changes if not.
    pub fn set(self, options: &mut Options, raw: &str) -> bool {
        use Opt::*;
        let raw = raw.trim();
        let valid = match self.input() {
            Check => raw.parse::<bool>().is_ok(),
            Choice(choices) => raw.parse::<usize>().is_ok_and(|i| i < choices.len()),
            Integer(min, max) => raw.parse::<i32>().is_ok_and(|v| (min..=max).contains(&v)),
            Number(min, max) => number(raw).is_some_and(|v| (min..=max).contains(&v)),
            Input::Color => defaults::hex(raw).is_some(),
            Text | Input::Multiline => raw.len() <= MAX_TEXT && !raw.chars().any(char::is_control),
        };
        if !valid {
            return false;
        }
        let index = || raw.parse::<usize>().unwrap_or(0);
        let mut put = |tag, id, key, value: Option<String>| options.set(View, tag, id, key, value);
        match self.place() {
            Plain(Spreadsheet, tag, None, key) => {
                if options.section(Spreadsheet).tag(tag, None).is_none() {
                    for shown in [
                        "showGrid",
                        "showColumnHeader",
                        "showRowHeader",
                        "showHScrollBar",
                        "showVScrollBar",
                        "allowToolTips",
                    ] {
                        options.set(Spreadsheet, tag, None, shown, Some("true".to_owned()));
                    }
                }
                options.set(Spreadsheet, tag, None, key, Some(raw.to_owned()))
            }
            Plain(section, tag, id, key) => {
                let value = match self {
                    // `1 : 2`, or the number the first axis is longer by
                    AxesRatio if raw.is_empty() => None,
                    AxesRatio => match ratio(raw) {
                        Some(ratio) => Some(ratio.to_string()),
                        None => return false,
                    },
                    _ => Some(raw.to_owned()),
                };
                options.set(section, tag, id, key, value)
            }
            Coded(section, tag, id, key, codes) => {
                options.set(section, tag, id, key, Some(codes[index()].to_owned()))
            }
            Place::Color(tag) => {
                let [r, g, b] = defaults::hex(raw).unwrap_or_default();
                put(tag, None, "r", Some(r.to_string()))
                    && put(tag, None, "g", Some(g.to_string()))
                    && put(tag, None, "b", Some(b.to_string()))
            }
            Bit(tag, key, bit) => {
                let bits = self.bits(options, tag, key);
                let bits = if raw == "true" {
                    bits | bit
                } else {
                    bits & !bit
                };
                options.set(View, tag, None, key, Some(bits.to_string()))
            }
            Own => match self {
                Rounding => {
                    let digits = Some(ROUNDING_DIGITS[index()].to_string());
                    let (set, clear) = if index() < ROUNDING_FIGURES {
                        ("decimals", "significantfigures")
                    } else {
                        ("significantfigures", "decimals")
                    };
                    options.set(Kernel, clear, None, "val", None);
                    options.set(Kernel, set, None, "val", digits)
                }
                AxesLine => {
                    let bold = self.bits(options, "lineStyle", "axes") & 2;
                    let style = AXES_LINES[index()] | bold;
                    options.set(View, "lineStyle", None, "axes", Some(style.to_string()))
                }
                XDistance | YDistance => {
                    let distance = match raw {
                        "" => None,
                        raw => match expression(raw).filter(|v| *v > 0.0) {
                            Some(distance) => Some(distance.to_string()),
                            None => return false,
                        },
                    };
                    let text = distance.is_some().then(|| raw.to_owned());
                    put("axis", self.axis(), "tickDistance", distance)
                        && put("axis", self.axis(), "tickExpression", text)
                }
                XCross | YCross => {
                    let at = number(raw).filter(|v| *v != 0.0).map(|v| v.to_string());
                    put("axis", self.axis(), "axisCrossEdge", None)
                        && put("axis", self.axis(), "axisCross", at)
                }
                XStick | YStick => {
                    let edge = (raw == "true").then(|| "true".to_owned());
                    put("axis", self.axis(), "axisCross", None)
                        && put("axis", self.axis(), "axisCrossEdge", edge)
                }
                GridX | GridY => {
                    let distance = match raw {
                        "" => None,
                        raw => match expression(raw).filter(|v| *v > 0.0) {
                            Some(distance) => Some(distance.to_string()),
                            None => return false,
                        },
                    };
                    let key = if self == GridX { "distX" } else { "distY" };
                    put("grid", None, key, distance)
                }
                GridAngle => {
                    let angle = number(raw).map(|v| v.to_radians().to_string());
                    put("grid", None, "distTheta", angle)
                }
                _ => self.set_shared(options, raw),
            },
        }
    }

    fn bits(self, options: &Options, tag: &str, key: &str) -> i32 {
        options
            .get(View, tag, None, key)
            .and_then(|value| value.parse().ok())
            .unwrap_or(if tag == "lineStyle" { 1 } else { 0 })
    }
}

/// The choice of a saved timeout (`AppD.setTooltipTimeout`): the next one
/// that is offered, and no end for what is no time.
fn timeout(value: &str) -> usize {
    let last = TIMEOUTS.len() - 1;
    match value.parse::<i32>() {
        Ok(seconds) if seconds > 0 => TIMEOUTS[..last]
            .iter()
            .position(|known| known.parse().is_ok_and(|known: i32| known >= seconds))
            .unwrap_or(last - 1),
        _ => last,
    }
}

/// The choice of a saved size (`handleMenuFont`).
fn gui_font(value: &str) -> Option<usize> {
    let size: i32 = value.parse().ok()?;
    if size <= 0 {
        return Some(0);
    }
    let sizes = GUI_FONTS.iter().skip(1);
    Some(
        sizes
            .enumerate()
            .find(|(_, known)| known.parse().is_ok_and(|known: i32| known >= size))
            .map_or(GUI_FONTS.len() - 1, |(at, _)| at + 1),
    )
}

/// `EuclidianStyleConstants.getLineStyleOptionsAxes`, without the bold bit.
const AXES_LINES: [i32; 5] = [0, 1, 9, 5, 13];

fn number(raw: &str) -> Option<f64> {
    raw.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

/// A number, or a multiple of π (`π/2`, `3 pi / 4`).
pub(crate) fn expression(raw: &str) -> Option<f64> {
    let text: String = raw
        .replace("pi", "π")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '*')
        .collect();
    let Some((factor, rest)) = text.split_once('π') else {
        return number(&text).or_else(|| {
            let (a, b) = text.split_once('/')?;
            Some(number(a)? / number(b)?).filter(|v| v.is_finite())
        });
    };
    let factor = if factor.is_empty() {
        1.0
    } else {
        number(factor)?
    };
    let divisor = match rest.strip_prefix('/') {
        Some(divisor) => number(divisor)?,
        None if rest.is_empty() => 1.0,
        None => return None,
    };
    Some(factor * std::f64::consts::PI / divisor).filter(|v| v.is_finite())
}

pub(crate) fn ratio(raw: &str) -> Option<f64> {
    match raw.split_once(':') {
        Some((x, y)) => Some(number(x.trim())? / number(y.trim())?),
        None => number(raw),
    }
    .filter(|v| v.is_finite() && *v > 0.0)
}

/// One axis as the drawing needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis<'a> {
    pub show: bool,
    pub numbers: bool,
    pub positive: bool,
    /// 0 major and minor ticks, 1 major ones, 2 none.
    pub ticks: usize,
    /// The distance of the numbers, if it is not automatic.
    pub distance: Option<f64>,
    pub label: &'a str,
    pub unit: &'a str,
    /// Where on the other axis it lies.
    pub cross: f64,
    pub stick: bool,
}

/// The decoration of the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane<'a> {
    pub axes: [Axis<'a>; 2],
    /// `None` where the document says nothing other than the program.
    pub axes_color: Option<[u8; 3]>,
    pub background: Option<[u8; 3]>,
    pub grid_color: Option<[u8; 3]>,
    pub axes_bold: bool,
    /// The index of the choices of `Opt::AxesLine`.
    pub axes_line: usize,
    pub serif: bool,
    pub bold: bool,
    pub italic: bool,
    pub grid: usize,
    pub grid_distance: [Option<f64>; 2],
    pub grid_angle: f64,
    /// The code of the line style, 0 for a full line.
    pub grid_line: i32,
    pub grid_bold: bool,
    /// The ratio `yscale : xscale`, if it is locked.
    pub ratio: Option<f64>,
    /// Lines get thicker as the view is zoomed in (`lineThicknessScaled`).
    pub line_scaled: bool,
}

impl<'a> Plane<'a> {
    /// Reads the options; nothing is kept, so a frame may call it.
    pub fn of(options: &'a Options) -> Self {
        let axis = |id: usize| {
            let get = |key| options.get(View, "axis", Some(id), key);
            let flag = |key, default| get(key).map_or(default, |value| value == "true");
            let number = |key| get(key)?.parse::<f64>().ok().filter(|v| v.is_finite());
            Axis {
                show: flag("show", true),
                numbers: flag("showNumbers", true),
                positive: flag("positiveAxis", false),
                ticks: get("tickStyle").and_then(|v| v.parse().ok()).unwrap_or(1),
                distance: number("tickDistance").filter(|v| *v > 0.0),
                label: get("label").unwrap_or_default(),
                unit: get("unitLabel").unwrap_or_default(),
                cross: number("axisCross").unwrap_or(0.0),
                stick: flag("axisCrossEdge", false),
            }
        };
        let get = |tag, key| options.get(View, tag, None, key);
        let bits = |tag, key, default| {
            get(tag, key)
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(default)
        };
        let color = |option: Opt| {
            let color = option.color(options);
            (defaults::hex(option.default()) != Some(color)).then_some(color)
        };
        let axes = bits("lineStyle", "axes", 1);
        let font = bits("labelStyle", "axes", 0);
        let distance = |key| {
            get("grid", key)?
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        let mut plane = Self {
            axes: [axis(0), axis(1)],
            axes_color: color(Opt::AxesColor),
            background: color(Opt::Background),
            grid_color: color(Opt::GridColor),
            axes_bold: axes & 2 != 0,
            axes_line: AXES_LINES
                .iter()
                .position(|&line| line == axes & !2)
                .unwrap_or(1),
            serif: get("labelStyle", "serif") == Some("true"),
            bold: font & 1 != 0,
            italic: font & 2 != 0,
            grid: bits("evSettings", "gridType", 3).clamp(0, 4) as usize,
            grid_distance: [distance("distX"), distance("distY")],
            grid_angle: distance("distTheta")
                .filter(|v| *v >= 0.005)
                .unwrap_or(std::f64::consts::PI / 6.0),
            grid_line: bits("lineStyle", "grid", 0),
            ratio: get("evSettings", "lockedAxesRatio")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && (1e-9..=1e9).contains(v)),
            grid_bold: get("evSettings", "gridIsBold") == Some("true"),
            line_scaled: get("evSettings", "lineThicknessScaled") == Some("true"),
        };
        if plane.grid == 2 {
            // `EuclidianView.isLockedAxesRatio`
            plane.ratio = Some(1.0);
        }
        plane
    }
}

/// The distances of the grid are set together (`EuclidianSettings
/// .setGridDistances`): an emptied one leaves both automatic, and a set one
/// gives the other the distance the grid shows now.
pub(crate) fn pair_grid_distances(options: &mut Options, emptied: bool, scales: [f64; 2]) {
    if emptied {
        for key in ["distX", "distY"] {
            options.set(View, "grid", None, key, None);
        }
        return;
    }
    let set = ["distX", "distY"].map(|key| options.get(View, "grid", None, key).is_some());
    if set[0] != set[1] {
        complete_grid(options, scales);
    }
}

/// A file has both distances of the grid or none, where a document may have
/// one of its own: the other is what the grid shows now.
pub(crate) fn complete_grid(options: &mut Options, scales: [f64; 2]) {
    if options.section(View).tag("grid", None).is_none() {
        return;
    }
    let plane = Plane::of(options);
    let numbering = plane.numbering(scales, crate::metrics::Metrics::default().numbering_px);
    let steps = plane.grid_steps(numbering);
    for (key, step) in ["distX", "distY"].into_iter().zip(steps) {
        options.set(View, "grid", None, key, Some(step.to_string()));
    }
}

/// The size of the axis numbers: three quarters of the font size of the
/// document, at least 10 points (`EuclidianView.initFontCoords`).
pub fn tick_font_size(font_size: f32) -> f32 {
    (font_size * 0.75).round().max(10.0)
}

impl Plane<'_> {
    /// How much thicker lines are drawn at the x scale `xscale`
    /// (`Drawable.updateStrokes`).
    pub fn line_scale(&self, xscale: f64) -> f32 {
        const SCALE_STANDARD: f64 = 50.0;
        if self.line_scaled && xscale.is_finite() && xscale > 0.0 {
            (xscale / SCALE_STANDARD).clamp(1e-3, 1e3) as f32
        } else {
            1.0
        }
    }

    /// The crossing in view pixels and the actual positions of the axes,
    /// including axes that are stuck to an edge.
    pub fn axis_pixels(
        &self,
        t: &ViewTransform,
        height: f64,
        tick_font: f32,
    ) -> ((f64, f64), (f64, f64)) {
        let (x, y) = t.world_to_screen(self.axes[1].cross, self.axes[0].cross);
        let axis_x = if self.axes[1].stick { 34.0 } else { x };
        let axis_y = if self.axes[0].stick {
            height - f64::from(tick_font) - 8.0
        } else {
            y
        };
        ((x, y), (axis_x, axis_y))
    }

    /// How far `(sx, sy)` is from each axis, in pixels; `None` where a
    /// square of half-width `threshold` does not meet the axis
    /// (`HitDetector.addXAxis`, `addYAxis`).
    pub fn axis_distances(
        &self,
        t: &ViewTransform,
        font_size: f32,
        (sx, sy): (f64, f64),
        threshold: f64,
    ) -> [Option<f64>; 2] {
        let ((turn_x, turn_y), (ox, oy)) =
            self.axis_pixels(t, t.height(), tick_font_size(font_size));
        let x = (sy - oy).abs();
        let y = (sx - ox).abs();
        [
            (x < threshold && (!self.axes[0].positive || sx - threshold > turn_x)).then_some(x),
            (y < threshold && (!self.axes[1].positive || sy - threshold < turn_y)).then_some(y),
        ]
    }

    /// Which axes are drawn while the axes are shown at all.
    pub fn shown_axes(&self) -> [bool; 2] {
        [self.axes[0].show, self.axes[1].show]
    }

    /// The distances of the numbers of the axes
    /// (`EuclidianView.setAxesIntervals`).
    pub fn numbering(&self, scales: [f64; 2], numbering_px: f64) -> [f64; 2] {
        std::array::from_fn(|i| match (self.axes[i].distance, self.axes[i].unit) {
            (Some(distance), _) => distance,
            (None, "π") => std::f64::consts::PI,
            _ => crate::ticks::numbering_step(scales[i], numbering_px),
        })
    }

    /// The distances of the grid lines: those of the numbers, unless the
    /// document has its own.
    pub fn grid_steps(&self, numbering: [f64; 2]) -> [f64; 2] {
        std::array::from_fn(|i| self.grid_distance[i].unwrap_or(numbering[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_keeps_the_values_it_can_have() {
        for &option in Opt::ALL {
            let values: Vec<String> = match option.input() {
                Check => vec!["true".into(), "false".into()],
                Choice(choices) => (0..choices.len()).map(|i| i.to_string()).collect(),
                Integer(min, max) => vec![min.to_string(), max.to_string()],
                Number(_, max) if max < 45.0 => vec!["0.5".into(), max.to_string()],
                Number(..) => vec!["45".into(), "1.5".into()],
                Input::Color => vec!["#123456".into()],
                Text | Input::Multiline => vec!["2".into(), String::new()],
            };
            let mut options = Options::default();
            for value in values {
                assert!(option.set(&mut options, &value), "{option:?} {value}");
                assert_eq!(option.value(&options), value, "{option:?}");
            }
            for wrong in ["\u{1}", "x\u{1}"] {
                let before = options.clone();
                assert!(!option.set(&mut options, wrong), "{option:?}");
                assert_eq!(options, before, "{option:?}");
            }
        }
    }

    #[test]
    fn options_that_share_an_attribute_keep_out_of_each_others_way() {
        let mut options = Options::default();
        assert!(Opt::AxesBold.set(&mut options, "true"));
        assert_eq!(Opt::AxesLine.value(&options), "1");
        assert!(Opt::AxesLine.set(&mut options, "4"));
        assert!(Opt::AxesBold.is_on(&options));
        assert!(Opt::AxesBold.set(&mut options, "false"));
        assert_eq!(Opt::AxesLine.value(&options), "4");
        assert!(Opt::LabelBold.set(&mut options, "true"));
        assert!(!Opt::LabelItalic.is_on(&options));
        // an axis has a place or keeps to the edge
        assert!(Opt::XCross.set(&mut options, "2"));
        assert!(Opt::XStick.set(&mut options, "true"));
        assert_eq!(Opt::XCross.value(&options), "0");
        // decimals or figures
        assert!(Opt::Rounding.set(&mut options, "9"));
        assert!(options.get(Kernel, "decimals", None, "val").is_none());
        assert!(Opt::Rounding.set(&mut options, "4"));
        assert!(options
            .get(Kernel, "significantfigures", None, "val")
            .is_none());
    }

    #[test]
    fn distances_may_be_multiples_of_pi() {
        let pi = std::f64::consts::PI;
        for (raw, value) in [
            ("2", 2.0),
            ("0,5", 0.5),
            ("1/4", 0.25),
            ("pi", pi),
            ("π / 2", pi / 2.0),
            ("3 pi/4", 3.0 * pi / 4.0),
            ("2*π", 2.0 * pi),
        ] {
            assert_eq!(expression(raw), Some(value), "{raw}");
        }
        for raw in ["", "x", "π2", "1/0", "pi/0", "inf"] {
            assert_eq!(expression(raw).filter(|v| *v > 0.0), None, "{raw}");
        }
        let mut options = Options::default();
        assert!(!Opt::GridX.set(&mut options, "-1"));
        assert!(Opt::XDistance.set(&mut options, "π/2"));
        assert_eq!(Opt::XDistance.value(&options), "π/2");
        assert_eq!(Plane::of(&options).axes[0].distance, Some(pi / 2.0));
        assert!(Opt::AxesRatio.set(&mut options, "1 : 2"));
        assert_eq!(Opt::AxesRatio.value(&options), "0.5");
    }

    #[test]
    fn a_plane_without_options_is_the_programs() {
        let options = Options::default();
        let plane = Plane::of(&options);
        assert_eq!(plane.axes_color, None);
        assert_eq!(plane.grid, 3);
        assert_eq!(plane.axes_line, 1);
        assert!(plane.axes.iter().all(|axis| axis.show && axis.numbers));
    }
}
