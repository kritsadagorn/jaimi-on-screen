//! Unit conversion: `5 km to mi`, `1 ไร่ กี่ตารางเมตร`, `100 f in c`, `5 ฟุต กี่เซน`, `2.5 GB to MB`,
//! `15 km/l to l/100km`. A unit alone (`5 ft`) converts to its usual partner (`1.524 m`). Data sizes use 1 KB =
//! 1024 bytes, as Windows shows them. US cups, pints and gallons.

use crate::num;
use crate::{Answer, Ctx, Lang, Query};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Length,
    Area,
    Volume,
    Mass,
    Temp,
    Speed,
    Data,
    Time,
    Energy,
    Fuel,
}

struct Unit {
    /// short English symbol, also the id
    id: &'static str,
    /// Thai name for answers in Thai
    th: &'static str,
    kind: Kind,
    /// base units in one of this (m, m², L, kg, m/s, byte, s, J); temperature and fuel use `convert`
    f: f64,
    names: &'static [&'static str],
    /// what a bare `5 <unit>` converts to
    partner: &'static str,
}

const fn u(
    id: &'static str,
    th: &'static str,
    kind: Kind,
    f: f64,
    names: &'static [&'static str],
    partner: &'static str,
) -> Unit {
    Unit { id, th, kind, f, names, partner }
}

use Kind::*;

#[rustfmt::skip]
const UNITS: &[Unit] = &[
    u("mm", "มม.", Length, 0.001, &["mm", "millimeter", "millimeters", "millimetre", "millimetres", "มม.", "มม", "มิลลิเมตร", "มิล"], "in"),
    u("cm", "ซม.", Length, 0.01, &["cm", "centimeter", "centimeters", "centimetre", "centimetres", "ซม.", "ซม", "เซนติเมตร", "เซ็นติเมตร", "เซนต์", "เซ็น", "เซน"], "in"),
    u("m", "เมตร", Length, 1.0, &["m", "meter", "meters", "metre", "metres", "เมตร"], "ft"),
    u("km", "กม.", Length, 1000.0, &["km", "kilometer", "kilometers", "kilometre", "kilometres", "กม.", "กม", "กิโลเมตร"], "mi"),
    u("in", "นิ้ว", Length, 0.0254, &["in", "inch", "inches", "นิ้ว", "\""], "cm"),
    u("ft", "ฟุต", Length, 0.3048, &["ft", "foot", "feet", "ฟุต", "'"], "m"),
    u("yd", "หลา", Length, 0.9144, &["yd", "yard", "yards", "หลา"], "m"),
    u("mi", "ไมล์", Length, 1609.344, &["mi", "mile", "miles", "ไมล์"], "km"),
    u("nmi", "ไมล์ทะเล", Length, 1852.0, &["nmi", "nautical mile", "nautical miles", "ไมล์ทะเล"], "km"),
    u("wa", "วา", Length, 2.0, &["วา"], "m"),
    u("sok", "ศอก", Length, 0.5, &["ศอก"], "cm"),
    u("khuep", "คืบ", Length, 0.25, &["คืบ"], "cm"),

    u("m²", "ตร.ม.", Area, 1.0, &["m2", "m²", "sq m", "sqm", "square meter", "square meters", "square metre", "square metres", "ตารางเมตร", "ตร.ม.", "ตร.ม", "ตรม."], "ft²"),
    u("km²", "ตร.กม.", Area, 1e6, &["km2", "km²", "sq km", "square kilometer", "square kilometers", "square kilometre", "square kilometres", "ตารางกิโลเมตร", "ตร.กม.", "ตร.กม"], "mi²"),
    u("mi²", "ตร.ไมล์", Area, 2_589_988.110_336, &["mi2", "mi²", "sq mi", "square mile", "square miles", "ตารางไมล์"], "km²"),
    u("ft²", "ตร.ฟุต", Area, 0.092_903_04, &["ft2", "ft²", "sq ft", "sqft", "square foot", "square feet", "ตารางฟุต"], "m²"),
    u("acre", "เอเคอร์", Area, 4_046.856_422_4, &["acre", "acres", "เอเคอร์"], "rai"),
    u("ha", "เฮกตาร์", Area, 10_000.0, &["ha", "hectare", "hectares", "เฮกตาร์", "เฮกแตร์"], "rai"),
    u("rai", "ไร่", Area, 1600.0, &["rai", "ไร่"], "m²"),
    u("ngan", "งาน", Area, 400.0, &["ngan", "งาน"], "m²"),
    u("sq wa", "ตารางวา", Area, 4.0, &["sq wa", "square wa", "ตารางวา", "ตร.ว.", "ตร.ว", "ตร.วา", "ตรว."], "m²"),

    u("ml", "มล.", Volume, 0.001, &["ml", "milliliter", "milliliters", "millilitre", "millilitres", "มล.", "มล", "มิลลิลิตร", "ซีซี", "cc"], "fl oz"),
    u("L", "ลิตร", Volume, 1.0, &["l", "liter", "liters", "litre", "litres", "ลิตร"], "gal"),
    u("m³", "ลบ.ม.", Volume, 1000.0, &["m3", "m³", "cubic meter", "cubic meters", "cubic metre", "cubic metres", "ลูกบาศก์เมตร", "ลบ.ม.", "ลบ.ม", "คิว"], "L"),
    u("tsp", "ช้อนชา", Volume, 0.004_928_921_593_75, &["tsp", "teaspoon", "teaspoons", "ช้อนชา"], "ml"),
    u("tbsp", "ช้อนโต๊ะ", Volume, 0.014_786_764_781_25, &["tbsp", "tablespoon", "tablespoons", "ช้อนโต๊ะ"], "ml"),
    u("cup", "ถ้วยตวง", Volume, 0.236_588_236_5, &["cup", "cups", "ถ้วยตวง", "ถ้วย"], "ml"),
    u("fl oz", "ออนซ์น้ำ", Volume, 0.029_573_529_562_5, &["fl oz", "floz", "fluid ounce", "fluid ounces", "ออนซ์น้ำ"], "ml"),
    u("pt", "ไพนต์", Volume, 0.473_176_473, &["pt", "pint", "pints", "ไพนต์"], "L"),
    u("qt", "ควอร์ต", Volume, 0.946_352_946, &["qt", "quart", "quarts", "ควอร์ต"], "L"),
    u("gal", "แกลลอน", Volume, 3.785_411_784, &["gal", "gallon", "gallons", "แกลลอน"], "L"),

    u("mg", "มก.", Mass, 1e-6, &["mg", "milligram", "milligrams", "มก.", "มก", "มิลลิกรัม"], "g"),
    u("g", "กรัม", Mass, 1e-3, &["g", "gram", "grams", "gramme", "grammes", "กรัม"], "oz"),
    u("kg", "กก.", Mass, 1.0, &["kg", "kgs", "kilo", "kilos", "kilogram", "kilograms", "กก.", "กก", "กิโลกรัม"], "lb"),
    u("t", "ตัน", Mass, 1000.0, &["t", "ton", "tons", "tonne", "tonnes", "ตัน"], "lb"),
    u("oz", "ออนซ์", Mass, 0.028_349_523_125, &["oz", "ounce", "ounces", "ออนซ์"], "g"),
    u("lb", "ปอนด์", Mass, 0.453_592_37, &["lb", "lbs", "pound", "pounds", "ปอนด์"], "kg"),
    u("st", "สโตน", Mass, 6.350_293_18, &["st", "stone", "stones", "สโตน"], "kg"),
    u("khit", "ขีด", Mass, 0.1, &["ขีด"], "g"),
    u("baht gold", "บาททอง", Mass, 0.015_244, &["baht gold", "gold baht", "บาททอง"], "g"),

    u("°C", "°C", Temp, 0.0, &["°c", "c", "celsius", "centigrade", "องศาเซลเซียส", "เซลเซียส", "องศา c", "องศา"], "°F"),
    u("°F", "°F", Temp, 0.0, &["°f", "f", "fahrenheit", "องศาฟาเรนไฮต์", "ฟาเรนไฮต์", "องศา f"], "°C"),
    u("K", "เคลวิน", Temp, 0.0, &["kelvin", "เคลวิน"], "°C"),

    u("km/h", "กม./ชม.", Speed, 1.0 / 3.6, &["km/h", "kmh", "kph", "kmph", "กม./ชม.", "กม./ชม", "กม/ชม", "กิโลเมตรต่อชั่วโมง", "กิโลต่อชั่วโมง"], "mph"),
    u("mph", "ไมล์/ชม.", Speed, 0.447_04, &["mph", "miles per hour", "ไมล์ต่อชั่วโมง"], "km/h"),
    u("m/s", "ม./วินาที", Speed, 1.0, &["m/s", "mps", "meters per second", "เมตรต่อวินาที"], "km/h"),
    u("knot", "นอต", Speed, 1852.0 / 3600.0, &["knot", "knots", "kn", "kt", "น็อต", "นอต"], "km/h"),

    u("B", "ไบต์", Data, 1.0, &["b", "byte", "bytes", "ไบต์"], "KB"),
    u("KB", "KB", Data, 1024.0, &["kb", "kib", "kilobyte", "kilobytes", "กิโลไบต์"], "MB"),
    u("MB", "MB", Data, 1_048_576.0, &["mb", "mib", "megabyte", "megabytes", "เมกะไบต์", "เมกกะไบต์", "เมก"], "GB"),
    u("GB", "GB", Data, 1_073_741_824.0, &["gb", "gib", "gigabyte", "gigabytes", "กิกะไบต์", "กิ๊กกะไบต์", "กิ๊ก", "กิก"], "MB"),
    u("TB", "TB", Data, 1_099_511_627_776.0, &["tb", "tib", "terabyte", "terabytes", "เทราไบต์", "เทระไบต์"], "GB"),

    u("s", "วินาที", Time, 1.0, &["s", "sec", "secs", "second", "seconds", "วินาที", "วิ"], "min"),
    u("min", "นาที", Time, 60.0, &["min", "mins", "minute", "minutes", "นาที"], "h"),
    u("h", "ชั่วโมง", Time, 3600.0, &["h", "hr", "hrs", "hour", "hours", "ชั่วโมง", "ชม.", "ชม"], "min"),
    u("day", "วัน", Time, 86_400.0, &["day", "days", "d", "วัน"], "h"),
    u("week", "สัปดาห์", Time, 604_800.0, &["week", "weeks", "wk", "wks", "สัปดาห์", "อาทิตย์"], "day"),
    u("month", "เดือน", Time, 2_629_746.0, &["month", "months", "เดือน"], "day"),
    u("year", "ปี", Time, 31_556_952.0, &["year", "years", "yr", "yrs", "ปี"], "day"),

    u("kcal", "กิโลแคลอรี", Energy, 4184.0, &["kcal", "calorie", "calories", "cal", "kilocalorie", "kilocalories", "กิโลแคลอรี่", "กิโลแคลอรี", "แคลอรี่", "แคลอรี", "แคล"], "kJ"),
    u("kJ", "กิโลจูล", Energy, 1000.0, &["kj", "kilojoule", "kilojoules", "กิโลจูล"], "kcal"),
    u("J", "จูล", Energy, 1.0, &["j", "joule", "joules", "จูล"], "kcal"),
    u("kWh", "kWh", Energy, 3.6e6, &["kwh", "kilowatt hour", "kilowatt hours", "กิโลวัตต์ชั่วโมง"], "kJ"),

    u("km/L", "กม./ลิตร", Fuel, 1.0, &["km/l", "kmpl", "km per liter", "km per litre", "กม./ลิตร", "กม/ลิตร", "กิโลต่อลิตร", "กิโลเมตรต่อลิตร"], "L/100km"),
    u("L/100km", "ลิตร/100 กม.", Fuel, 1.0, &["l/100km", "l/100 km", "l per 100km", "ลิตร/100กม.", "ลิตร/100 กม.", "ลิตร/100กม", "ลิตรต่อร้อยกิโล"], "km/L"),
    u("mpg", "mpg", Fuel, 1.0, &["mpg", "miles per gallon"], "km/L"),
];

/// "กิโล" is a kilogram or a kilometer: whichever the other unit is.
const KILO: &[&str] = &["กิโล", "โล"];

/// A unit name at the start of `s`, longest first: (index into UNITS, or None for "กิโล", bytes used).
fn unit_at(s: &str) -> Option<(Option<usize>, usize)> {
    let mut best: Option<(Option<usize>, usize)> = None;
    let mut consider = |idx: Option<usize>, name: &str| {
        if !s.starts_with(name) || best.is_some_and(|(_, len)| len >= name.len()) {
            return;
        }
        // English names end at a non-letter ("m" is not the start of "mango")
        if name.is_ascii() && !num::word_end(&s[name.len()..]) {
            return;
        }
        best = Some((idx, name.len()));
    };
    for (i, unit) in UNITS.iter().enumerate() {
        for name in unit.names {
            consider(Some(i), name);
        }
    }
    for name in KILO {
        consider(None, name);
    }
    best
}

fn by_id(id: &str) -> usize {
    UNITS.iter().position(|u| u.id == id).expect("a partner unit exists")
}

pub(crate) fn run(q: &Query, ctx: &mut Ctx) -> Option<Answer> {
    let mut t = q.text.as_str();
    for p in ["convert", "แปลงหน่วย", "แปลง", "how much is", "how many is"] {
        if let Some(r) = t.strip_prefix(p) {
            t = r.trim_start();
        }
    }
    // the amount comes first
    if !t.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let (v, used) = num::lead(t)?;
    let rest = t[used..].trim_start();
    let (a, alen) = unit_at(rest)?;
    let mut rest = rest[alen..].trim_start();
    for c in ["into", "to", "in", "as", "=", "->", "→", "เป็น", "เท่ากับกี่", "เท่ากับ", "ได้กี่", "คือกี่", "กี่", "แปลงเป็น"]
    {
        if let Some(r) = rest.strip_prefix(c) {
            rest = r.trim_start();
            break;
        }
    }
    let b = if rest.is_empty() {
        None
    } else {
        let (b, blen) = unit_at(rest)?;
        let tail = rest[blen..].trim();
        if !["", "เท่าไหร่", "เท่าไร", "บ้าง"].contains(&tail) {
            return None;
        }
        Some(b)
    };
    let (a, b) = match (a, b) {
        (Some(a), None) => (a, by_id(UNITS[a].partner)),
        (Some(a), Some(Some(b))) => (a, b),
        // กิโล: whatever the other side is
        (None, Some(Some(b))) => (if UNITS[b].kind == Length { by_id("km") } else { by_id("kg") }, b),
        (Some(a), Some(None)) => (a, if UNITS[a].kind == Length { by_id("km") } else { by_id("kg") }),
        _ => return None,
    };
    let (ua, ub) = (&UNITS[a], &UNITS[b]);
    if ua.kind != ub.kind || a == b {
        return None;
    }
    let res = convert(v, ua, ub)?;
    let res = if ua.kind == Temp { (res * 100.0).round() / 100.0 } else { num::round_sig(res, 6) };
    let name = |x: &Unit| -> &'static str {
        match ctx.lang {
            Lang::En => x.id,
            Lang::Th => x.th,
        }
    };
    let body = match ua.kind {
        Temp | Fuel => format!("{} {} = {} {}", num::fmt(v), name(ua), num::fmt(res), name(ub)),
        _ => format!("1 {} = {} {}", name(ua), num::fmt(num::round_sig(ua.f / ub.f, 6)), name(ub)),
    };
    Some(Answer::new(format!("{} {}", num::fmt(res), name(ub)), body, num::plain(res)))
}

fn convert(v: f64, a: &Unit, b: &Unit) -> Option<f64> {
    Some(match a.kind {
        Temp => {
            let c = match a.id {
                "°F" => (v - 32.0) * 5.0 / 9.0,
                "K" => v - 273.15,
                _ => v,
            };
            match b.id {
                "°F" => c * 9.0 / 5.0 + 32.0,
                "K" => c + 273.15,
                _ => c,
            }
        }
        Fuel => {
            const MPG: f64 = 0.425_143_707;
            let kml = match a.id {
                "L/100km" if v != 0.0 => 100.0 / v,
                "L/100km" => return None,
                "mpg" => v * MPG,
                _ => v,
            };
            match b.id {
                "L/100km" if kml != 0.0 => 100.0 / kml,
                "L/100km" => return None,
                "mpg" => kml / MPG,
                _ => kml,
            }
        }
        _ => v * a.f / b.f,
    })
}

#[cfg(test)]
mod tests {
    use crate::Lang::{En, Th};
    use crate::testing::*;

    #[test]
    fn converts() {
        for (s, want) in [
            ("5 km to mi", "3.10686 mi"),
            ("convert 10 kg to lb", "22.0462 lb"),
            ("100 f in c", "37.78 °C"),
            ("37c to f", "98.6 °F"),
            ("5 ft in cm", "152.4 cm"),
            ("5 in to cm", "12.7 cm"),
            ("5 ft", "1.524 m"),
            ("2.5 gb to mb", "2,560 MB"),
            ("15 km/l to l/100km", "6.66667 L/100km"),
            ("60 mph to km/h", "96.5606 km/h"),
            ("1 acre to rai", "2.52929 rai"),
            ("90 min to h", "1.5 h"),
            ("250 kcal to kj", "1,046 kJ"),
            ("3 cups to ml", "709.765 ml"),
        ] {
            assert_eq!(title(En, s), want, "{s}");
        }
    }

    #[test]
    fn thai_units() {
        for (s, want) in [
            ("1 ไร่ กี่ตารางเมตร", "1,600 ตร.ม."),
            ("5 ฟุต กี่เซน", "152.4 ซม."),
            ("แปลง 5 กม เป็นไมล์", "3.10686 ไมล์"),
            ("20 องศาเซลเซียส เป็นฟาเรนไฮต์", "68 °F"),
            ("5 กิโล เป็น ปอนด์", "11.0231 ปอนด์"),
            ("10 กิโล เป็นไมล์", "6.21371 ไมล์"),
            ("2 ขีด กี่กรัม", "200 กรัม"),
            ("1 บาททอง กี่กรัม", "15.244 กรัม"),
            ("10 นาที เป็นวินาที", "600 วินาที"),
            ("1 งาน กี่ตารางวา", "100 ตารางวา"),
        ] {
            assert_eq!(title(Th, s), want, "{s}");
        }
    }

    #[test]
    fn needs_two_units_of_one_kind() {
        for s in ["5 km to kg", "5 กิโล", "5 apples to oranges", "5 mango", "km to mi"] {
            assert_eq!(title(En, s), "<none>", "{s}");
        }
    }
}
