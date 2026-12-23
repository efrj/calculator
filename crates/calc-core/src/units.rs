use serde::{Deserialize, Serialize};

use crate::evaluator::Number;
use crate::lexer::CalcError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitDef {
    pub id: String,
    pub symbol: String,
    pub name_pt: String,
    pub name_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitCategoryDef {
    pub id: String,
    pub name_pt: String,
    pub name_en: String,
    pub units: Vec<UnitDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertedUnitItem {
    pub unit_id: String,
    pub symbol: String,
    pub name_pt: String,
    pub name_en: String,
    pub formatted: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionResult {
    pub category: String,
    pub from_unit: String,
    pub to_unit: String,
    pub input_value: f64,
    pub primary_formatted: String,
    pub primary_value: f64,
    pub all_units: Vec<ConvertedUnitItem>,
}

struct InternalUnit {
    id: &'static str,
    symbol: &'static str,
    name_pt: &'static str,
    name_en: &'static str,
    /// Factor to base SI unit (for linear categories)
    factor_to_base: f64,
}

struct InternalCategory {
    id: &'static str,
    name_pt: &'static str,
    name_en: &'static str,
    units: &'static [InternalUnit],
}

const LENGTH_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "nm", symbol: "nm", name_pt: "Nanômetro", name_en: "Nanometer", factor_to_base: 1e-9 },
    InternalUnit { id: "um", symbol: "µm", name_pt: "Micrômetro", name_en: "Micrometer", factor_to_base: 1e-6 },
    InternalUnit { id: "mm", symbol: "mm", name_pt: "Milímetro", name_en: "Millimeter", factor_to_base: 1e-3 },
    InternalUnit { id: "cm", symbol: "cm", name_pt: "Centímetro", name_en: "Centimeter", factor_to_base: 1e-2 },
    InternalUnit { id: "m", symbol: "m", name_pt: "Metro", name_en: "Meter", factor_to_base: 1.0 },
    InternalUnit { id: "km", symbol: "km", name_pt: "Quilômetro", name_en: "Kilometer", factor_to_base: 1e3 },
    InternalUnit { id: "in", symbol: "in", name_pt: "Polegada", name_en: "Inch", factor_to_base: 0.0254 },
    InternalUnit { id: "ft", symbol: "ft", name_pt: "Pé", name_en: "Foot", factor_to_base: 0.3048 },
    InternalUnit { id: "yd", symbol: "yd", name_pt: "Jarda", name_en: "Yard", factor_to_base: 0.9144 },
    InternalUnit { id: "mi", symbol: "mi", name_pt: "Milha", name_en: "Mile", factor_to_base: 1609.344 },
    InternalUnit { id: "nmi", symbol: "nmi", name_pt: "Milha Náutica", name_en: "Nautical Mile", factor_to_base: 1852.0 },
    InternalUnit { id: "ly", symbol: "ly", name_pt: "Ano-luz", name_en: "Light-year", factor_to_base: 9.460_730_472_580_8e15 },
];

const MASS_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "ug", symbol: "µg", name_pt: "Micrograma", name_en: "Microgram", factor_to_base: 1e-9 },
    InternalUnit { id: "mg", symbol: "mg", name_pt: "Miligrama", name_en: "Milligram", factor_to_base: 1e-6 },
    InternalUnit { id: "g", symbol: "g", name_pt: "Grama", name_en: "Gram", factor_to_base: 1e-3 },
    InternalUnit { id: "kg", symbol: "kg", name_pt: "Quilograma", name_en: "Kilogram", factor_to_base: 1.0 },
    InternalUnit { id: "t", symbol: "t", name_pt: "Tonelada Métrica", name_en: "Metric Ton", factor_to_base: 1000.0 },
    InternalUnit { id: "oz", symbol: "oz", name_pt: "Onça", name_en: "Ounce", factor_to_base: 0.028_349_523_125 },
    InternalUnit { id: "lb", symbol: "lb", name_pt: "Libra", name_en: "Pound", factor_to_base: 0.453_592_37 },
    InternalUnit { id: "arroba", symbol: "@", name_pt: "Arroba (BR)", name_en: "Arroba (BR)", factor_to_base: 15.0 },
];

const TEMPERATURE_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "c", symbol: "°C", name_pt: "Celsius", name_en: "Celsius", factor_to_base: 1.0 },
    InternalUnit { id: "f", symbol: "°F", name_pt: "Fahrenheit", name_en: "Fahrenheit", factor_to_base: 1.0 },
    InternalUnit { id: "k", symbol: "K", name_pt: "Kelvin", name_en: "Kelvin", factor_to_base: 1.0 },
    InternalUnit { id: "r", symbol: "°R", name_pt: "Rankine", name_en: "Rankine", factor_to_base: 1.0 },
];

const DATA_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "bit", symbol: "bit", name_pt: "Bit", name_en: "Bit", factor_to_base: 0.125 },
    InternalUnit { id: "B", symbol: "B", name_pt: "Byte", name_en: "Byte", factor_to_base: 1.0 },
    InternalUnit { id: "KB", symbol: "KB", name_pt: "Kilobyte (SI 10³)", name_en: "Kilobyte (SI 10³)", factor_to_base: 1e3 },
    InternalUnit { id: "KiB", symbol: "KiB", name_pt: "Kibibyte (IEC 2¹⁰)", name_en: "Kibibyte (IEC 2¹⁰)", factor_to_base: 1024.0 },
    InternalUnit { id: "MB", symbol: "MB", name_pt: "Megabyte (SI 10⁶)", name_en: "Megabyte (SI 10⁶)", factor_to_base: 1e6 },
    InternalUnit { id: "MiB", symbol: "MiB", name_pt: "Mebibyte (IEC 2²⁰)", name_en: "Mebibyte (IEC 2²⁰)", factor_to_base: 1_048_576.0 },
    InternalUnit { id: "GB", symbol: "GB", name_pt: "Gigabyte (SI 10⁹)", name_en: "Gigabyte (SI 10⁹)", factor_to_base: 1e9 },
    InternalUnit { id: "GiB", symbol: "GiB", name_pt: "Gibibyte (IEC 2³⁰)", name_en: "Gibibyte (IEC 2³⁰)", factor_to_base: 1_073_741_824.0 },
    InternalUnit { id: "TB", symbol: "TB", name_pt: "Terabyte (SI 10¹²)", name_en: "Terabyte (SI 10¹²)", factor_to_base: 1e12 },
    InternalUnit { id: "TiB", symbol: "TiB", name_pt: "Tebibyte (IEC 2⁴⁰)", name_en: "Tebibyte (IEC 2⁴⁰)", factor_to_base: 1_099_511_627_776.0 },
    InternalUnit { id: "PB", symbol: "PB", name_pt: "Petabyte (SI 10¹⁵)", name_en: "Petabyte (SI 10¹⁵)", factor_to_base: 1e15 },
];

const TIME_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "ns", symbol: "ns", name_pt: "Nanosegundo", name_en: "Nanosecond", factor_to_base: 1e-9 },
    InternalUnit { id: "us", symbol: "µs", name_pt: "Microsegundo", name_en: "Microsecond", factor_to_base: 1e-6 },
    InternalUnit { id: "ms", symbol: "ms", name_pt: "Milissegundo", name_en: "Millisecond", factor_to_base: 1e-3 },
    InternalUnit { id: "s", symbol: "s", name_pt: "Segundo", name_en: "Second", factor_to_base: 1.0 },
    InternalUnit { id: "min", symbol: "min", name_pt: "Minuto", name_en: "Minute", factor_to_base: 60.0 },
    InternalUnit { id: "h", symbol: "h", name_pt: "Hora", name_en: "Hour", factor_to_base: 3600.0 },
    InternalUnit { id: "day", symbol: "d", name_pt: "Dia", name_en: "Day", factor_to_base: 86_400.0 },
    InternalUnit { id: "week", symbol: "sem", name_pt: "Semana", name_en: "Week", factor_to_base: 604_800.0 },
    InternalUnit { id: "year", symbol: "ano", name_pt: "Ano (365.25 d)", name_en: "Year (365.25 d)", factor_to_base: 31_557_600.0 },
];

const SPEED_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "mps", symbol: "m/s", name_pt: "Metros por segundo", name_en: "Meters per second", factor_to_base: 1.0 },
    InternalUnit { id: "kmh", symbol: "km/h", name_pt: "Quilômetros por hora", name_en: "Kilometers per hour", factor_to_base: 1.0 / 3.6 },
    InternalUnit { id: "mph", symbol: "mph", name_pt: "Milhas por hora", name_en: "Miles per hour", factor_to_base: 0.44704 },
    InternalUnit { id: "kn", symbol: "kn", name_pt: "Nó (Náutico)", name_en: "Knot", factor_to_base: 1852.0 / 3600.0 },
    InternalUnit { id: "mach", symbol: "Mach", name_pt: "Mach (nível do mar)", name_en: "Mach (sea level)", factor_to_base: 340.29 },
    InternalUnit { id: "c", symbol: "c", name_pt: "Velocidade da Luz", name_en: "Speed of Light", factor_to_base: 299_792_458.0 },
];

const AREA_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "cm2", symbol: "cm²", name_pt: "Centímetro quadrado", name_en: "Square centimeter", factor_to_base: 1e-4 },
    InternalUnit { id: "m2", symbol: "m²", name_pt: "Metro quadrado", name_en: "Square meter", factor_to_base: 1.0 },
    InternalUnit { id: "ha", symbol: "ha", name_pt: "Hectare", name_en: "Hectare", factor_to_base: 10_000.0 },
    InternalUnit { id: "alq_sp", symbol: "alq", name_pt: "Alqueire Paulista", name_en: "Alqueire Paulista (BR)", factor_to_base: 24_200.0 },
    InternalUnit { id: "km2", symbol: "km²", name_pt: "Quilômetro quadrado", name_en: "Square kilometer", factor_to_base: 1e6 },
    InternalUnit { id: "ft2", symbol: "ft²", name_pt: "Pé quadrado", name_en: "Square foot", factor_to_base: 0.092_903_04 },
    InternalUnit { id: "ac", symbol: "ac", name_pt: "Acre", name_en: "Acre", factor_to_base: 4_046.856_422_4 },
];

const VOLUME_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "ml", symbol: "mL", name_pt: "Mililitro", name_en: "Milliliter", factor_to_base: 1e-3 },
    InternalUnit { id: "l", symbol: "L", name_pt: "Litro", name_en: "Liter", factor_to_base: 1.0 },
    InternalUnit { id: "m3", symbol: "m³", name_pt: "Metro cúbico", name_en: "Cubic meter", factor_to_base: 1000.0 },
    InternalUnit { id: "fl_oz", symbol: "fl oz", name_pt: "Onça fluida (EUA)", name_en: "Fluid ounce (US)", factor_to_base: 0.029_573_529_562_5 },
    InternalUnit { id: "cup", symbol: "cup", name_pt: "Xícara (EUA)", name_en: "Cup (US)", factor_to_base: 0.236_588_236_5 },
    InternalUnit { id: "gal", symbol: "gal", name_pt: "Galão (EUA)", name_en: "Gallon (US)", factor_to_base: 3.785_411_784 },
];

const ENERGY_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "j", symbol: "J", name_pt: "Joule", name_en: "Joule", factor_to_base: 1.0 },
    InternalUnit { id: "kj", symbol: "kJ", name_pt: "Quilojoule", name_en: "Kilojoule", factor_to_base: 1e3 },
    InternalUnit { id: "cal", symbol: "cal", name_pt: "Caloria", name_en: "Calorie", factor_to_base: 4.184 },
    InternalUnit { id: "kcal", symbol: "kcal", name_pt: "Quilocaloria", name_en: "Kilocalorie", factor_to_base: 4184.0 },
    InternalUnit { id: "wh", symbol: "Wh", name_pt: "Watt-hora", name_en: "Watt-hour", factor_to_base: 3600.0 },
    InternalUnit { id: "kwh", symbol: "kWh", name_pt: "Quilowatt-hora", name_en: "Kilowatt-hour", factor_to_base: 3_600_000.0 },
    InternalUnit { id: "ev", symbol: "eV", name_pt: "Elétron-volt", name_en: "Electronvolt", factor_to_base: 1.602_176_634e-19 },
    InternalUnit { id: "btu", symbol: "BTU", name_pt: "BTU", name_en: "BTU", factor_to_base: 1_055.055_852_62 },
];

const POWER_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "mw", symbol: "mW", name_pt: "Miliwatt", name_en: "Milliwatt", factor_to_base: 1e-3 },
    InternalUnit { id: "w", symbol: "W", name_pt: "Watt", name_en: "Watt", factor_to_base: 1.0 },
    InternalUnit { id: "kw", symbol: "kW", name_pt: "Quilowatt", name_en: "Kilowatt", factor_to_base: 1e3 },
    InternalUnit { id: "mw_mega", symbol: "MW", name_pt: "Megawatt", name_en: "Megawatt", factor_to_base: 1e6 },
    InternalUnit { id: "cv", symbol: "cv", name_pt: "Cavalo-vapor (métrico)", name_en: "Metric Horsepower (cv)", factor_to_base: 735.49875 },
    InternalUnit { id: "hp", symbol: "hp", name_pt: "Horsepower (mecânico)", name_en: "Mechanical Horsepower", factor_to_base: 745.699_872 },
];

const PRESSURE_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "pa", symbol: "Pa", name_pt: "Pascal", name_en: "Pascal", factor_to_base: 1.0 },
    InternalUnit { id: "kpa", symbol: "kPa", name_pt: "Quilopascal", name_en: "Kilopascal", factor_to_base: 1e3 },
    InternalUnit { id: "bar", symbol: "bar", name_pt: "Bar", name_en: "Bar", factor_to_base: 100_000.0 },
    InternalUnit { id: "atm", symbol: "atm", name_pt: "Atmosfera padrão", name_en: "Standard Atmosphere", factor_to_base: 101_325.0 },
    InternalUnit { id: "psi", symbol: "psi", name_pt: "PSI (lbf/in²)", name_en: "PSI", factor_to_base: 6_894.757_293_168 },
    InternalUnit { id: "mmhg", symbol: "mmHg", name_pt: "Milímetro de Mercúrio", name_en: "mmHg (Torr)", factor_to_base: 133.322_387_415 },
];

const ANGLE_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "deg", symbol: "°", name_pt: "Grau", name_en: "Degree", factor_to_base: 1.0 },
    InternalUnit { id: "rad", symbol: "rad", name_pt: "Radiano", name_en: "Radian", factor_to_base: 180.0 / std::f64::consts::PI },
    InternalUnit { id: "grad", symbol: "grad", name_pt: "Grado", name_en: "Gradian", factor_to_base: 0.9 },
    InternalUnit { id: "arcmin", symbol: "′", name_pt: "Minuto de arco", name_en: "Arcminute", factor_to_base: 1.0 / 60.0 },
    InternalUnit { id: "arcsec", symbol: "″", name_pt: "Segundo de arco", name_en: "Arcsecond", factor_to_base: 1.0 / 3600.0 },
    InternalUnit { id: "turn", symbol: "tr", name_pt: "Volta completa", name_en: "Turn", factor_to_base: 360.0 },
];

const FREQUENCY_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "hz", symbol: "Hz", name_pt: "Hertz", name_en: "Hertz", factor_to_base: 1.0 },
    InternalUnit { id: "khz", symbol: "kHz", name_pt: "Quilohertz", name_en: "Kilohertz", factor_to_base: 1e3 },
    InternalUnit { id: "mhz", symbol: "MHz", name_pt: "Megahertz", name_en: "Megahertz", factor_to_base: 1e6 },
    InternalUnit { id: "ghz", symbol: "GHz", name_pt: "Gigahertz", name_en: "Gigahertz", factor_to_base: 1e9 },
    InternalUnit { id: "rpm", symbol: "RPM", name_pt: "Rotações por minuto", name_en: "Revolutions per minute", factor_to_base: 1.0 / 60.0 },
];

const FUEL_UNITS: &[InternalUnit] = &[
    InternalUnit { id: "kml", symbol: "km/L", name_pt: "Quilômetros por litro", name_en: "Kilometers per liter", factor_to_base: 1.0 },
    InternalUnit { id: "l100km", symbol: "L/100km", name_pt: "Litros por 100 km", name_en: "Liters per 100 km", factor_to_base: 1.0 },
    InternalUnit { id: "mpg_us", symbol: "mpg (EUA)", name_pt: "Milhas por galão (EUA)", name_en: "Miles per gallon (US)", factor_to_base: 0.425_143_707 },
    InternalUnit { id: "mpg_uk", symbol: "mpg (UK)", name_pt: "Milhas por galão (UK)", name_en: "Miles per gallon (UK)", factor_to_base: 0.354_006_19 },
];

const ALL_CATEGORIES: &[InternalCategory] = &[
    InternalCategory { id: "length", name_pt: "Comprimento", name_en: "Length", units: LENGTH_UNITS },
    InternalCategory { id: "mass", name_pt: "Massa", name_en: "Mass & Weight", units: MASS_UNITS },
    InternalCategory { id: "temperature", name_pt: "Temperatura", name_en: "Temperature", units: TEMPERATURE_UNITS },
    InternalCategory { id: "data", name_pt: "Dados Digitais", name_en: "Digital Storage", units: DATA_UNITS },
    InternalCategory { id: "time", name_pt: "Tempo", name_en: "Time", units: TIME_UNITS },
    InternalCategory { id: "speed", name_pt: "Velocidade", name_en: "Speed", units: SPEED_UNITS },
    InternalCategory { id: "area", name_pt: "Área", name_en: "Area", units: AREA_UNITS },
    InternalCategory { id: "volume", name_pt: "Volume", name_en: "Volume", units: VOLUME_UNITS },
    InternalCategory { id: "energy", name_pt: "Energia", name_en: "Energy", units: ENERGY_UNITS },
    InternalCategory { id: "power", name_pt: "Potência", name_en: "Power", units: POWER_UNITS },
    InternalCategory { id: "pressure", name_pt: "Pressão", name_en: "Pressure", units: PRESSURE_UNITS },
    InternalCategory { id: "angle", name_pt: "Ângulo", name_en: "Angle", units: ANGLE_UNITS },
    InternalCategory { id: "frequency", name_pt: "Frequência", name_en: "Frequency", units: FREQUENCY_UNITS },
    InternalCategory { id: "fuel", name_pt: "Combustível", name_en: "Fuel Economy", units: FUEL_UNITS },
];

pub fn list_unit_categories() -> Vec<UnitCategoryDef> {
    ALL_CATEGORIES
        .iter()
        .map(|cat| UnitCategoryDef {
            id: cat.id.to_string(),
            name_pt: cat.name_pt.to_string(),
            name_en: cat.name_en.to_string(),
            units: cat
                .units
                .iter()
                .map(|u| UnitDef {
                    id: u.id.to_string(),
                    symbol: u.symbol.to_string(),
                    name_pt: u.name_pt.to_string(),
                    name_en: u.name_en.to_string(),
                })
                .collect(),
        })
        .collect()
}

pub fn convert_unit(
    category_id: &str,
    from_id: &str,
    to_id: &str,
    value: f64,
) -> Result<ConversionResult, CalcError> {
    if !value.is_finite() {
        return Err(CalcError::DomainError("Valor numérico inválido".into()));
    }
    let cat = ALL_CATEGORIES
        .iter()
        .find(|c| c.id.eq_ignore_ascii_case(category_id))
        .ok_or_else(|| CalcError::DomainError(format!("Categoria desconhecida: '{}'", category_id)))?;

    let from_u = cat
        .units
        .iter()
        .find(|u| u.id.eq_ignore_ascii_case(from_id))
        .ok_or_else(|| CalcError::DomainError(format!("Unidade de origem desconhecida: '{}'", from_id)))?;

    let to_u = cat
        .units
        .iter()
        .find(|u| u.id.eq_ignore_ascii_case(to_id))
        .ok_or_else(|| CalcError::DomainError(format!("Unidade de destino desconhecida: '{}'", to_id)))?;

    let convert_single = |target: &InternalUnit| -> Result<f64, CalcError> {
        if cat.id == "temperature" {
            let kelvin = match from_u.id {
                "c" => value + 273.15,
                "f" => (value - 32.0) * 5.0 / 9.0 + 273.15,
                "k" => value,
                "r" => value * 5.0 / 9.0,
                _ => unreachable!(),
            };
            Ok(match target.id {
                "c" => kelvin - 273.15,
                "f" => (kelvin - 273.15) * 9.0 / 5.0 + 32.0,
                "k" => kelvin,
                "r" => kelvin * 9.0 / 5.0,
                _ => unreachable!(),
            })
        } else if cat.id == "fuel" {
            if value <= 0.0 {
                return Err(CalcError::DomainError(
                    "Consumo de combustível deve ser maior que zero".into(),
                ));
            }
            let kml = if from_u.id == "l100km" {
                100.0 / value
            } else {
                value * from_u.factor_to_base
            };
            Ok(if target.id == "l100km" {
                100.0 / kml
            } else {
                kml / target.factor_to_base
            })
        } else {
            let base = value * from_u.factor_to_base;
            Ok(base / target.factor_to_base)
        }
    };

    let primary_value = convert_single(to_u)?;
    let primary_formatted = format_unit_number(primary_value);

    let mut all_units = Vec::with_capacity(cat.units.len());
    for u in cat.units {
        let v = convert_single(u)?;
        all_units.push(ConvertedUnitItem {
            unit_id: u.id.to_string(),
            symbol: u.symbol.to_string(),
            name_pt: u.name_pt.to_string(),
            name_en: u.name_en.to_string(),
            formatted: format_unit_number(v),
            value: v,
        });
    }

    Ok(ConversionResult {
        category: cat.id.to_string(),
        from_unit: from_u.id.to_string(),
        to_unit: to_u.id.to_string(),
        input_value: value,
        primary_formatted,
        primary_value,
        all_units,
    })
}

fn format_unit_number(v: f64) -> String {
    if let Ok(num) = Number::from_f64(v) {
        num.format_clean()
    } else {
        format!("{}", v)
    }
}
