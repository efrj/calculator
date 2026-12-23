use chrono::{Datelike, Duration, Months, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

use crate::lexer::CalcError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearlyGrowthRow {
    pub year: u32,
    pub total_invested: f64,
    pub interest_earned: f64,
    pub balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompoundInterestResult {
    pub future_value: f64,
    pub total_invested: f64,
    pub total_interest: f64,
    pub effective_annual_rate_pct: f64,
    pub schedule: Vec<YearlyGrowthRow>,
}

pub fn calculate_compound_interest(
    principal: f64,
    monthly_contribution: f64,
    annual_rate_pct: f64,
    years: u32,
    contribute_at_beginning: bool,
) -> Result<CompoundInterestResult, CalcError> {
    if years == 0 || years > 200 {
        return Err(CalcError::DomainError(
            "Período em anos deve estar entre 1 e 200".into(),
        ));
    }
    if !principal.is_finite() || !monthly_contribution.is_finite() || !annual_rate_pct.is_finite() {
        return Err(CalcError::DomainError("Parâmetros financeiros inválidos".into()));
    }

    let monthly_rate = (annual_rate_pct / 100.0) / 12.0;
    let effective_annual_rate_pct = ((1.0 + monthly_rate).powi(12) - 1.0) * 100.0;

    let mut balance = principal;
    let mut invested = principal;
    let mut schedule = Vec::with_capacity(years as usize);

    for yr in 1..=years {
        for _ in 0..12 {
            if contribute_at_beginning {
                balance += monthly_contribution;
                invested += monthly_contribution;
                balance *= 1.0 + monthly_rate;
            } else {
                balance *= 1.0 + monthly_rate;
                balance += monthly_contribution;
                invested += monthly_contribution;
            }
        }
        schedule.push(YearlyGrowthRow {
            year: yr,
            total_invested: round2(invested),
            interest_earned: round2(balance - invested),
            balance: round2(balance),
        });
    }

    Ok(CompoundInterestResult {
        future_value: round2(balance),
        total_invested: round2(invested),
        total_interest: round2(balance - invested),
        effective_annual_rate_pct: (effective_annual_rate_pct * 10000.0).round() / 10000.0,
        schedule,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AmortizationSystem {
    Price,
    Sac,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmortizationRow {
    pub installment: u32,
    pub payment: f64,
    pub principal_part: f64,
    pub interest_part: f64,
    pub remaining_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanResult {
    pub system: AmortizationSystem,
    pub first_payment: f64,
    pub last_payment: f64,
    pub total_paid: f64,
    pub total_interest: f64,
    pub schedule: Vec<AmortizationRow>,
}

pub fn calculate_loan(
    loan_amount: f64,
    monthly_rate_pct: f64,
    months: u32,
    system: AmortizationSystem,
) -> Result<LoanResult, CalcError> {
    if loan_amount <= 0.0 || !loan_amount.is_finite() {
        return Err(CalcError::DomainError(
            "Valor financiado deve ser maior que zero".into(),
        ));
    }
    if months == 0 || months > 1200 {
        return Err(CalcError::DomainError(
            "Número de parcelas deve estar entre 1 e 1200".into(),
        ));
    }
    if monthly_rate_pct < 0.0 || !monthly_rate_pct.is_finite() {
        return Err(CalcError::DomainError(
            "Taxa mensal não pode ser negativa".into(),
        ));
    }

    let i = monthly_rate_pct / 100.0;
    let mut schedule = Vec::with_capacity(months as usize);
    let mut remaining = loan_amount;
    let mut total_paid = 0.0;
    let mut total_interest = 0.0;

    match system {
        AmortizationSystem::Price => {
            let pmt = if i == 0.0 {
                loan_amount / (months as f64)
            } else {
                let factor = (1.0 + i).powi(months as i32);
                loan_amount * (i * factor) / (factor - 1.0)
            };

            for m in 1..=months {
                let interest = remaining * i;
                let principal_part = pmt - interest;
                remaining = (remaining - principal_part).max(0.0);
                total_paid += pmt;
                total_interest += interest;
                schedule.push(AmortizationRow {
                    installment: m,
                    payment: round2(pmt),
                    principal_part: round2(principal_part),
                    interest_part: round2(interest),
                    remaining_balance: round2(if m == months { 0.0 } else { remaining }),
                });
            }
        }
        AmortizationSystem::Sac => {
            let const_amort = loan_amount / (months as f64);
            for m in 1..=months {
                let interest = remaining * i;
                let pmt = const_amort + interest;
                remaining = (remaining - const_amort).max(0.0);
                total_paid += pmt;
                total_interest += interest;
                schedule.push(AmortizationRow {
                    installment: m,
                    payment: round2(pmt),
                    principal_part: round2(const_amort),
                    interest_part: round2(interest),
                    remaining_balance: round2(if m == months { 0.0 } else { remaining }),
                });
            }
        }
    }

    let first_payment = schedule.first().map(|r| r.payment).unwrap_or(0.0);
    let last_payment = schedule.last().map(|r| r.payment).unwrap_or(0.0);

    Ok(LoanResult {
        system,
        first_payment,
        last_payment,
        total_paid: round2(total_paid),
        total_interest: round2(total_interest),
        schedule,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateDiffResult {
    pub start_date: String,
    pub end_date: String,
    pub is_negative: bool,
    pub years: i32,
    pub months: u32,
    pub days: u32,
    pub total_days: i64,
    pub total_weeks: i64,
    pub remaining_days_after_weeks: i64,
    pub business_days: i64,
}

pub fn calculate_date_diff(start_iso: &str, end_iso: &str) -> Result<DateDiffResult, CalcError> {
    let d1 = NaiveDate::parse_from_str(start_iso.trim(), "%Y-%m-%d")
        .map_err(|_| CalcError::SyntaxError(format!("Data inicial inválida: '{}'", start_iso)))?;
    let d2 = NaiveDate::parse_from_str(end_iso.trim(), "%Y-%m-%d")
        .map_err(|_| CalcError::SyntaxError(format!("Data final inválida: '{}'", end_iso)))?;

    let (from, to, is_negative) = if d1 <= d2 {
        (d1, d2, false)
    } else {
        (d2, d1, true)
    };

    let total_days = (to - from).num_days();
    let total_weeks = total_days / 7;
    let remaining_days_after_weeks = total_days % 7;

    // Exact calendar decomposition: years, months, days
    let mut years = to.year() - from.year();
    let mut months = to.month() as i32 - from.month() as i32;
    if to.day() < from.day() {
        months -= 1;
    }
    if months < 0 {
        years -= 1;
        months += 12;
    }
    let total_months_shift = (years * 12 + months) as u32;
    let anchor = from
        .checked_add_months(Months::new(total_months_shift))
        .unwrap_or(from);
    let days = (to - anchor).num_days().max(0) as u32;

    // Fast O(1) business days count (Mon..Fri)
    let business_days = count_business_days(from, to);

    Ok(DateDiffResult {
        start_date: d1.format("%Y-%m-%d").to_string(),
        end_date: d2.format("%Y-%m-%d").to_string(),
        is_negative,
        years,
        months: months as u32,
        days,
        total_days: if is_negative { -total_days } else { total_days },
        total_weeks,
        remaining_days_after_weeks,
        business_days: if is_negative { -business_days } else { business_days },
    })
}

fn count_business_days(from: NaiveDate, to: NaiveDate) -> i64 {
    let total = (to - from).num_days();
    if total <= 0 {
        return 0;
    }
    let full_weeks = total / 7;
    let rem = total % 7;
    let mut biz = full_weeks * 5;
    let mut curr = from + Duration::days(full_weeks * 7);
    for _ in 0..rem {
        if !matches!(curr.weekday(), Weekday::Sat | Weekday::Sun) {
            biz += 1;
        }
        curr += Duration::days(1);
    }
    biz
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateOffsetResult {
    pub result_date: String,
    pub weekday_index: u32, // 0 = Monday .. 6 = Sunday
    pub iso_week: u32,
    pub day_of_year: u32,
}

pub fn calculate_date_offset(
    start_iso: &str,
    add_years: i32,
    add_months: i32,
    add_days: i64,
) -> Result<DateOffsetResult, CalcError> {
    let base = NaiveDate::parse_from_str(start_iso.trim(), "%Y-%m-%d")
        .map_err(|_| CalcError::SyntaxError(format!("Data inválida: '{}'", start_iso)))?;

    let total_months = (add_years as i64) * 12 + (add_months as i64);
    let after_months = if total_months >= 0 {
        base.checked_add_months(Months::new(total_months as u32))
    } else {
        base.checked_sub_months(Months::new((-total_months) as u32))
    }
    .ok_or(CalcError::Overflow)?;

    let final_date = after_months
        .checked_add_signed(Duration::days(add_days))
        .ok_or(CalcError::Overflow)?;

    Ok(DateOffsetResult {
        result_date: final_date.format("%Y-%m-%d").to_string(),
        weekday_index: final_date.weekday().num_days_from_monday(),
        iso_week: final_date.iso_week().week(),
        day_of_year: final_date.ordinal(),
    })
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
