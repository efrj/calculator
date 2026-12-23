pub mod evaluator;
pub mod finance_date;
pub mod graph;
pub mod lexer;
pub mod parser;
pub mod programmer;
pub mod rpn;
pub mod scratchpad;
pub mod units;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use crate::evaluator::{evaluate_expression, AngleMode};
    use crate::finance_date::{
        calculate_compound_interest, calculate_date_diff, calculate_date_offset, calculate_loan,
        AmortizationSystem,
    };
    use crate::graph::{evaluate_graph, GraphRequest};
    use crate::programmer::{
        apply_programmer_op, format_programmer_value, parse_programmer_int, toggle_programmer_bit,
        WordSize,
    };
    use crate::rpn::RpnEngine;
    use crate::scratchpad::evaluate_scratchpad;
    use crate::units::convert_unit;

    #[test]
    fn exact_decimal_eliminates_ieee754_float_errors() {
        let r1 = evaluate_expression("0.1 + 0.2", AngleMode::Deg).unwrap();
        assert_eq!(r1.formatted, "0.3");

        let r2 = evaluate_expression("0.3 - 0.1", AngleMode::Deg).unwrap();
        assert_eq!(r2.formatted, "0.2");

        let r3 = evaluate_expression("1.005 * 100", AngleMode::Deg).unwrap();
        assert_eq!(r3.formatted, "100.5");
    }

    #[test]
    fn algebraic_precedence_and_implicit_multiplication() {
        // -2^2 = -4 while (-2)^2 = 4
        assert_eq!(
            evaluate_expression("-2^2", AngleMode::Deg).unwrap().formatted,
            "-4"
        );
        assert_eq!(
            evaluate_expression("(-2)^2", AngleMode::Deg).unwrap().formatted,
            "4"
        );
        // Right-associative power: 2^3^2 = 2^9 = 512
        assert_eq!(
            evaluate_expression("2^3^2", AngleMode::Deg).unwrap().formatted,
            "512"
        );
        // Implicit multiplication: 2(3+4) = 14, (2+3)(4+5) = 45
        assert_eq!(
            evaluate_expression("2(3 + 4)", AngleMode::Deg).unwrap().formatted,
            "14"
        );
        assert_eq!(
            evaluate_expression("(2+3)(4+5)", AngleMode::Deg).unwrap().formatted,
            "45"
        );
    }

    #[test]
    fn contextual_percentages_and_fractions() {
        // 100 + 15% = 115, 200 - 25% = 150, 200 * 15% = 30
        assert_eq!(
            evaluate_expression("100 + 15%", AngleMode::Deg).unwrap().formatted,
            "115"
        );
        assert_eq!(
            evaluate_expression("200 - 25%", AngleMode::Deg).unwrap().formatted,
            "150"
        );
        assert_eq!(
            evaluate_expression("200 * 15%", AngleMode::Deg).unwrap().formatted,
            "30"
        );

        // Exact fraction synthesis: 1/3 + 1/6 = 0.5 -> "1/2"
        let frac = evaluate_expression("1/3 + 1/6", AngleMode::Deg).unwrap();
        assert_eq!(frac.formatted, "0.5");
        assert_eq!(frac.fraction.as_deref(), Some("1/2"));
    }

    #[test]
    fn exact_special_angle_trigonometry() {
        assert_eq!(
            evaluate_expression("sin(180)", AngleMode::Deg).unwrap().formatted,
            "0"
        );
        assert_eq!(
            evaluate_expression("cos(90)", AngleMode::Deg).unwrap().formatted,
            "0"
        );
        assert_eq!(
            evaluate_expression("sin(30)", AngleMode::Deg).unwrap().formatted,
            "0.5"
        );
        assert_eq!(
            evaluate_expression("tan(45)", AngleMode::Deg).unwrap().formatted,
            "1"
        );
        // tan(90 deg) must report domain error (vertical asymptote), not 1.63e16
        assert!(evaluate_expression("tan(90)", AngleMode::Deg).is_err());

        // Radians: sin(pi) = 0, cos(pi) = -1
        assert_eq!(
            evaluate_expression("sin(pi)", AngleMode::Rad).unwrap().formatted,
            "0"
        );
        assert_eq!(
            evaluate_expression("cos(pi)", AngleMode::Rad).unwrap().formatted,
            "-1"
        );
        // Gradians: sin(100) = 1
        assert_eq!(
            evaluate_expression("sin(100)", AngleMode::Grad).unwrap().formatted,
            "1"
        );
    }

    #[test]
    fn combinatorics_factorials_and_bitwise_in_expressions() {
        assert_eq!(
            evaluate_expression("5!", AngleMode::Deg).unwrap().formatted,
            "120"
        );
        assert_eq!(
            evaluate_expression("10 nCr 3", AngleMode::Deg).unwrap().formatted,
            "120"
        );
        assert_eq!(
            evaluate_expression("5 nPr 2", AngleMode::Deg).unwrap().formatted,
            "20"
        );
        assert_eq!(
            evaluate_expression("gcd(48, 18)", AngleMode::Deg).unwrap().formatted,
            "6"
        );
        assert_eq!(
            evaluate_expression("lcm(12, 18)", AngleMode::Deg).unwrap().formatted,
            "36"
        );
        assert_eq!(
            evaluate_expression("0xFF + 0b1010", AngleMode::Deg).unwrap().formatted,
            "265"
        );
    }

    #[test]
    fn smart_scratchpad_variables_and_subtotals() {
        let doc = "# Orçamento Mensal\nsalario = 8000\naluguel = 2200\nmercado = 1300\nlucro = salario - aluguel - mercado\nsum";
        let res = evaluate_scratchpad(doc, AngleMode::Deg);
        assert_eq!(res.lines[1].formatted.as_deref(), Some("8000"));
        assert_eq!(res.lines[4].formatted.as_deref(), Some("4500"));
        // sum of 8000 + 2200 + 1300 + 4500 = 16000
        assert_eq!(res.lines[5].formatted.as_deref(), Some("16000"));
    }

    #[test]
    fn rpn_engine_exact_precision_and_undo() {
        let mut rpn = RpnEngine::new();
        rpn.push_input("0.1", AngleMode::Deg).unwrap();
        rpn.push_input("0.2", AngleMode::Deg).unwrap();
        let state = rpn.apply_op("+", AngleMode::Deg).unwrap();
        assert_eq!(state.stack.len(), 1);
        assert_eq!(state.stack[0].formatted, "0.3");

        // Undo restores [0.1, 0.2]
        let undone = rpn.apply_op("undo", AngleMode::Deg).unwrap();
        assert_eq!(undone.stack.len(), 2);
        assert_eq!(undone.stack[0].formatted, "0.1");
        assert_eq!(undone.stack[1].formatted, "0.2");
    }

    #[test]
    fn programmer_64bit_full_precision_and_signed_twos_complement() {
        // Test full 64-bit u64::MAX (> 2^53 JS float limit!)
        let max_val = parse_programmer_int("FFFF_FFFF_FFFF_FFFF", 16, WordSize::Qword).unwrap();
        assert_eq!(max_val, u64::MAX);
        let view = format_programmer_value(max_val, WordSize::Qword, true);
        assert_eq!(view.unsigned_dec, "18446744073709551615");
        assert_eq!(view.signed_dec, "-1");
        assert_eq!(view.popcount, 64);

        // Toggle bit 0 of 0 -> 1
        let toggled = toggle_programmer_bit("0", 0, WordSize::Byte, false).unwrap();
        assert_eq!(toggled.active_dec, "1");

        // Rotate left on 8-bit 0x81 -> 0x03
        let rotated = apply_programmer_op("rol", "129", None, WordSize::Byte, false).unwrap();
        assert_eq!(rotated.active_dec, "3");
    }

    #[test]
    fn unit_conversions_temperature_data_and_fuel() {
        let c_to_f = convert_unit("temperature", "c", "f", 100.0).unwrap();
        assert!((c_to_f.primary_value - 212.0).abs() < 1e-9);

        let gib_to_mib = convert_unit("data", "GiB", "MiB", 1.0).unwrap();
        assert!((gib_to_mib.primary_value - 1024.0).abs() < 1e-9);

        // Inverse fuel economy: 10 km/L == 10 L/100km, 20 km/L == 5 L/100km
        let fuel = convert_unit("fuel", "kml", "l100km", 20.0).unwrap();
        assert!((fuel.primary_value - 5.0).abs() < 1e-9);
    }

    #[test]
    fn financial_price_sac_and_date_calculations() {
        let ci = calculate_compound_interest(10_000.0, 500.0, 12.0, 2, false).unwrap();
        assert!(ci.future_value > ci.total_invested);
        assert_eq!(ci.total_invested, 22_000.0);

        let price = calculate_loan(12_000.0, 1.0, 12, AmortizationSystem::Price).unwrap();
        let sac = calculate_loan(12_000.0, 1.0, 12, AmortizationSystem::Sac).unwrap();
        // In SAC, first payment > last payment and total interest < Price total interest
        assert!(sac.first_payment > sac.last_payment);
        assert!(sac.total_interest < price.total_interest);

        let diff = calculate_date_diff("2026-01-01", "2026-01-15").unwrap();
        assert_eq!(diff.total_days, 14);
        assert_eq!(diff.business_days, 10);

        let offset = calculate_date_offset("2026-03-10", 1, 2, 5).unwrap();
        assert_eq!(offset.result_date, "2027-05-15");
    }

    #[test]
    fn graphing_roots_and_simpson_integral() {
        let req = GraphRequest {
            expressions: vec!["x^2 - 4".to_string()],
            x_min: -5.0,
            x_max: 5.0,
            samples: 201,
            angle_mode: AngleMode::Rad,
            show_derivative: true,
            integral_bounds: Some((0.0, 3.0)), // ∫_0^3 (x^2 - 4) dx = [x^3/3 - 4x]_0^3 = 9 - 12 = -3
        };
        let resp = evaluate_graph(&req).unwrap();
        assert_eq!(resp.series.len(), 1);
        let s = &resp.series[0];
        let integral = s.integral_value.unwrap();
        assert!((integral - (-3.0)).abs() < 1e-5);
        // Should detect roots at x = -2 and x = 2, and minimum at (0, -4)
        let roots: Vec<f64> = s
            .special_points
            .iter()
            .filter(|p| p.kind == "root")
            .map(|p| p.x)
            .collect();
        assert!(roots.iter().any(|r| (*r - (-2.0)).abs() < 1e-3));
        assert!(roots.iter().any(|r| (*r - 2.0).abs() < 1e-3));
    }
}
