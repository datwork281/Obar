//! Converting units inside search: `5 km to mi`, `70 kg sang lb`, `100 °F = C`.
use crate::{calc, search};

/// What is measured. Only units of one kind turn into each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Length,
    Mass,
    Heat,
    Volume,
    Area,
    Speed,
    Time,
    Data,
    Energy,
    Power,
    Pressure,
}
use Kind::*;

struct Unit {
    kind: Kind,
    /// As it is written in the answer.
    sign: &'static str,
    /// How many of the basic unit of its kind it is.
    size: f64,
    /// Where it starts counting, in the basic unit. Only degrees have this.
    from: f64,
    /// What people type, apart from the sign. Capitals and marks do not matter.
    names: &'static [&'static str],
}
const fn unit(kind: Kind, sign: &'static str, size: f64, names: &'static [&'static str]) -> Unit {
    Unit { kind, sign, size, from: 0.0, names }
}
const fn heat(sign: &'static str, size: f64, from: f64, names: &'static [&'static str]) -> Unit {
    Unit { kind: Heat, sign, size, from, names }
}

const UNITS: &[Unit] = &[
    unit(Length, "mm", 0.001, &["millimeter", "millimeters", "millimetre", "millimetres", "milimét", "li"]),
    unit(Length, "cm", 0.01, &["centimeter", "centimeters", "centimetre", "centimetres", "xentimét", "phân"]),
    unit(Length, "dm", 0.1, &["decimeter", "decimetre", "đêximét"]),
    unit(Length, "m", 1.0, &["meter", "meters", "metre", "metres", "mét"]),
    unit(Length, "km", 1000.0, &["kilometer", "kilometers", "kilometre", "kilometres", "kilomét", "cây số"]),
    unit(Length, "in", 0.0254, &["inch", "inches", "\"", "″"]),
    unit(Length, "ft", 0.3048, &["foot", "feet", "'", "′"]),
    unit(Length, "yd", 0.9144, &["yard", "yards"]),
    unit(Length, "mi", 1609.344, &["mile", "miles", "dặm"]),
    unit(Length, "nmi", 1852.0, &["nautical mile", "nautical miles", "hải lý"]),
    unit(Mass, "mg", 1e-6, &["milligram", "milligrams", "miligam"]),
    unit(Mass, "g", 0.001, &["gram", "grams", "gam"]),
    unit(Mass, "lạng", 0.1, &[]),
    unit(Mass, "kg", 1.0, &["kilo", "kilos", "kilogram", "kilograms", "kilôgam", "ký", "kí", "cân"]),
    unit(Mass, "yến", 10.0, &[]),
    unit(Mass, "tạ", 100.0, &[]),
    unit(Mass, "t", 1000.0, &["ton", "tons", "tonne", "tonnes", "tấn"]),
    unit(Mass, "oz", 0.028349523125, &["ounce", "ounces"]),
    unit(Mass, "lb", 0.45359237, &["lbs", "pound", "pounds"]),
    unit(Mass, "st", 6.35029318, &["stone", "stones"]),
    heat("°C", 1.0, 273.15, &["c", "celsius", "độ c"]),
    heat("°F", 5.0 / 9.0, 459.67 * 5.0 / 9.0, &["f", "fahrenheit", "độ f"]),
    heat("K", 1.0, 0.0, &["kelvin"]),
    unit(Volume, "ml", 0.001, &["milliliter", "milliliters", "millilitre", "mililít", "cc", "cm3", "cm³"]),
    unit(Volume, "l", 1.0, &["liter", "liters", "litre", "litres", "lít", "dm3", "dm³"]),
    unit(Volume, "m³", 1000.0, &["m3", "khối", "mét khối"]),
    unit(Volume, "tsp", 0.00492892159375, &["teaspoon", "teaspoons"]),
    unit(Volume, "tbsp", 0.01478676478125, &["tablespoon", "tablespoons"]),
    unit(Volume, "fl oz", 0.0295735295625, &["floz", "fluid ounce", "fluid ounces"]),
    unit(Volume, "cup", 0.2365882365, &["cups"]),
    unit(Volume, "pt", 0.473176473, &["pint", "pints"]),
    unit(Volume, "gal", 3.785411784, &["gallon", "gallons"]),
    unit(Area, "cm²", 0.0001, &["cm2"]),
    unit(Area, "m²", 1.0, &["m2", "sqm", "mét vuông"]),
    unit(Area, "ha", 10_000.0, &["hectare", "hectares", "hécta"]),
    unit(Area, "km²", 1e6, &["km2", "kilomét vuông"]),
    unit(Area, "ft²", 0.09290304, &["ft2", "sqft", "sq ft", "square feet"]),
    unit(Area, "ac", 4046.8564224, &["acre", "acres"]),
    unit(Speed, "km/h", 1.0 / 3.6, &["kmh", "kph", "km/giờ"]),
    unit(Speed, "m/s", 1.0, &["mps", "m/giây"]),
    unit(Speed, "mph", 0.44704, &["mi/h"]),
    unit(Speed, "kn", 1852.0 / 3600.0, &["knot", "knots", "hải lý/giờ"]),
    unit(Time, "ms", 0.001, &["millisecond", "milliseconds", "mili giây"]),
    unit(Time, "s", 1.0, &["sec", "second", "seconds", "giây"]),
    unit(Time, "min", 60.0, &["mins", "minute", "minutes", "phút"]),
    unit(Time, "h", 3600.0, &["hr", "hour", "hours", "giờ", "tiếng"]),
    unit(Time, "d", 86_400.0, &["day", "days", "ngày"]),
    unit(Time, "wk", 604_800.0, &["week", "weeks", "tuần"]),
    unit(Data, "B", 1.0, &["byte", "bytes"]),
    unit(Data, "KB", 1e3, &["kilobyte", "kilobytes"]),
    unit(Data, "MB", 1e6, &["megabyte", "megabytes"]),
    unit(Data, "GB", 1e9, &["gigabyte", "gigabytes"]),
    unit(Data, "TB", 1e12, &["terabyte", "terabytes"]),
    unit(Data, "KiB", 1024.0, &[]),
    unit(Data, "MiB", 1_048_576.0, &[]),
    unit(Data, "GiB", 1_073_741_824.0, &[]),
    unit(Data, "TiB", 1_099_511_627_776.0, &[]),
    unit(Energy, "J", 1.0, &["joule", "joules"]),
    unit(Energy, "kJ", 1000.0, &["kilojoule", "kilojoules"]),
    unit(Energy, "cal", 4.184, &["calorie"]),
    unit(Energy, "kcal", 4184.0, &["calories", "calo"]),
    unit(Energy, "kWh", 3.6e6, &["số điện"]),
    unit(Power, "W", 1.0, &["watt", "watts", "oát"]),
    unit(Power, "kW", 1000.0, &["kilowatt", "kilowatts"]),
    unit(Power, "hp", 745.699_871_582_270_2, &["horsepower", "mã lực"]),
    unit(Pressure, "Pa", 1.0, &["pascal"]),
    unit(Pressure, "kPa", 1000.0, &[]),
    unit(Pressure, "bar", 100_000.0, &[]),
    unit(Pressure, "psi", 6_894.757_293_168, &[]),
    unit(Pressure, "atm", 101_325.0, &[]),
];

/// The words between what there is and what is wanted.
const BETWEEN: [&str; 9] = ["to", "in", "sang", "ra", "thành", "bằng", "=", "->", "→"];

fn plain(s: &str) -> String {
    s.chars().map(search::fold).collect()
}
fn find(s: &str) -> Option<&'static Unit> {
    let s = plain(s.trim());
    // With its marks left out `tấn` is `tan` and `tạ` is `ta`: nothing here is called the same as something else.
    UNITS.iter().find(|u| plain(u.sign) == s || u.names.iter().any(|n| plain(n) == s))
}

/// What a conversion comes to, and the sign of its unit. `comma`: as for the calculator.
pub fn convert(src: &str, comma: bool) -> Option<(f64, &'static str)> {
    let words: Vec<&str> = src.split_whitespace().collect();
    // From the right, as `in` is a unit as well: `5 in in cm`.
    (1..words.len().saturating_sub(1)).rev().filter(|&i| BETWEEN.contains(&words[i].to_lowercase().as_str())).find_map(|i| {
        let to = find(&words[i + 1..].join(" "))?;
        let from = words[..i].join(" ");
        let at = from.find(|c: char| !(c.is_ascii_digit() || " .,+-*/()".contains(c)))?;
        let (n, name) = from.split_at(at);
        let (n, unit) = (calc::number(n, comma)?, find(name)?);
        if unit.kind != to.kind || n < 0.0 && unit.kind != Heat {
            return None;
        }
        let basic = n * unit.size + unit.from;
        // Nothing is colder than nothing.
        if basic < -1e-9 {
            return None;
        }
        Some((rounded((basic - to.from) / to.size), to.sign))
    })
}

/// Six figures are enough, but whole numbers stay whole.
fn rounded(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let after = (5 - v.abs().log10().floor() as i32).clamp(0, 10);
    let k = 10f64.powi(after);
    (v * k).round() / k
}

#[cfg(test)]
mod tests {
    use super::*;
    fn says(s: &str) -> Option<String> {
        convert(s, false).map(|(v, u)| format!("{} {u}", calc::show(v)))
    }
    #[test]
    fn one_unit_into_another() {
        for (s, want) in [
            ("5 km to mi", "3.10686 mi"),
            ("70 kg to lb", "154.324 lb"),
            ("70kg sang lb", "154.324 lb"),
            ("100 F to C", "37.7778 °C"),
            ("-40 °C to °F", "-40 °F"),
            ("0 c to f", "32 °F"),
            ("37 độ C ra độ F", "98.6 °F"),
            ("5 in in cm", "12.7 cm"),
            ("5 IN TO CM", "12.7 cm"),
            ("1,500 m to km", "1.5 km"),
            ("1/2 cup to ml", "118.294 ml"),
            ("2 tấn = kg", "2000 kg"),
            ("3 tạ -> yến", "30 yến"),
            ("1 dặm sang km", "1.60934 km"),
            ("6 ft to m", "1.8288 m"),
            ("100 km/h to mph", "62.1371 mph"),
            ("90 phút ra giờ", "1.5 h"),
            ("1 GiB to MB", "1073.74 MB"),
            ("123456789 m to cm", "12345678900 cm"),
            ("2 fl oz to ml", "59.1471 ml"),
            ("150 mã lực ra kW", "111.855 kW"),
        ] {
            assert_eq!(says(s).as_deref(), Some(want), "{s}");
        }
        assert_eq!(convert("1,5 km to m", true), Some((1500.0, "m")));
    }
    #[test]
    fn what_is_no_conversion() {
        for s in ["", "to", "5 km", "km to mi", "5 km to", "5 km to kg", "5 km to the moon", "how to cook", "5 to 6", "-5 km to mi", "-300 c to f", "1/0 km to m", "made in m", "2 3 km to m"] {
            assert_eq!(convert(s, false), None, "{s}");
        }
    }
    #[test]
    fn no_name_means_two_things() {
        let mut seen = std::collections::HashMap::new();
        for u in UNITS {
            assert!(u.size > 0.0);
            for n in u.names.iter().chain([&u.sign]) {
                if let Some(was) = seen.insert(plain(n), u.sign) {
                    assert_eq!(was, u.sign, "{n}");
                }
            }
        }
    }
}
