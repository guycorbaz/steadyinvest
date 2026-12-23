//! Explicit-case suite for `core::ssg` (Story 1.8, AC 2–8): a hand-computed Tutorial-style
//! worked example covering all five sections, the binding spec-§9 degenerate-input table
//! (each engine row), and the normative boundary comparators (spec §7).
//!
//! Every expected value is hand-computed once from the spec formulas and cross-checked
//! against the other sections (1.7 lesson: internally-consistent fixtures). Exact arithmetic
//! is asserted with `assert_eq!`; values that pass through a fractional `powd` or a
//! non-terminating quotient are asserted within an explicit tiny epsilon (Spike C: the
//! series error is ≤ ~1e-27 relative — far inside 1e-18).

use rust_decimal::Decimal;
use steadyinvest_core::normalize::{
    CanonicalFinancials, PlausibilityKey, RawAmount, RawYear, normalize,
};
use steadyinvest_core::ssg::{
    CalcFinding, CriterionFact, EstimateSource, ForecastLowOption, JudgmentInputs,
    MarketObservations, NoStart, NoTrendLine, PricePosition, ProjectionStart, QualityFlagKey,
    SsgOutputs, StartFallback, StartPoint, TtmForStart, UpsideDownside, Zone, compute,
    projected_from,
};

fn d(s: &str) -> Decimal {
    s.parse()
        .unwrap_or_else(|_| panic!("bad decimal literal {s:?}"))
}

fn amt(s: &str) -> Option<RawAmount> {
    Some(RawAmount {
        value: d(s),
        currency: "USD".to_string(),
    })
}

/// One fully-populated raw year (all 7 value fields).
#[allow(clippy::too_many_arguments)]
fn full_year(
    year: i32,
    sales: &str,
    eps: &str,
    high: &str,
    low: &str,
    dividend: &str,
    ptp: &str,
    book_value: &str,
) -> RawYear {
    let mut y = RawYear::empty(year);
    y.sales = amt(sales);
    y.eps = amt(eps);
    y.high_price = amt(high);
    y.low_price = amt(low);
    y.dividend_per_share = amt(dividend);
    y.pre_tax_profit = amt(ptp);
    y.book_value_per_share = amt(book_value);
    y
}

fn canonical(years: Vec<RawYear>) -> CanonicalFinancials {
    normalize(steadyinvest_core::normalize::RawFinancials {
        native_currency: "USD".to_string(),
        years,
        splits: vec![],
    })
    .expect("structurally valid fixture")
}

/// The worked example: 5 usable years of 10%/yr sales & EPS growth (exact powers of 1.1),
/// constant high P/E 20 / low P/E 10 / payout 30% / ROE 20%, PTP marching down 12→8%.
fn tutorial_financials() -> CanonicalFinancials {
    canonical(vec![
        //              sales      eps       high      low       div       ptp        bvps
        full_year(
            2021, "1000", "1.00", "20.00", "10.00", "0.30", "120", "5.00",
        ),
        full_year(
            2022, "1100", "1.10", "22.00", "11.00", "0.33", "121", "5.50",
        ),
        full_year(
            2023, "1210", "1.21", "24.20", "12.10", "0.363", "121", "6.05",
        ),
        full_year(
            2024, "1331", "1.331", "26.62", "13.31", "0.3993", "119.79", "6.655",
        ),
        full_year(
            2025, "1464.1", "1.4641", "29.282", "14.641", "0.43923", "117.128", "7.3205",
        ),
    ])
}

fn tutorial_judgment() -> JudgmentInputs {
    let mut j = JudgmentInputs::empty();
    // Direct high-EPS judgment (wins over the derived 1.4641 × 1.1^5 = 2.357947691);
    // 2.48832 = 18 × 1.2^5 / 18 — chosen so the §5 annualised rate is exactly 20%.
    j.estimated_high_eps = Some(d("2.48832"));
    j.estimated_low_eps = Some(d("1.40"));
    j.projected_sales_growth_pct = Some(d("10"));
    j.projected_eps_growth_pct = Some(d("10"));
    j.judged_avg_high_pe = Some(d("18"));
    j.judged_avg_low_pe = Some(d("9"));
    j.forecast_low_option = ForecastLowOption::AvgLowPeTimesEps;
    j.present_full_year_dividend = Some(d("0.45"));
    j
}

fn tutorial_observations() -> MarketObservations {
    let mut o = MarketObservations::empty();
    o.current_price = Some(d("18"));
    o.ttm_eps = Some(d("1.60"));
    o.ttm_start = TtmForStart::Usable {
        value: d("1.60"),
        period_end: Some("2026-03-31".to_string()),
    };
    o.latest_quarter_sales = Some(d("400"));
    o.year_ago_quarter_sales = Some(d("320")); // +25%
    o.latest_quarter_eps = Some(d("0.40"));
    o.year_ago_quarter_eps = Some(d("0.32")); // +25%
    o
}

#[track_caller]
fn assert_close(actual: Option<Decimal>, expected: &str, eps: &str, label: &str) {
    let actual = actual.unwrap_or_else(|| panic!("{label}: expected ~{expected}, got None"));
    let diff = (actual - d(expected)).abs();
    assert!(
        diff <= d(eps),
        "{label}: expected {expected} ± {eps}, got {actual} (diff {diff})"
    );
}

// ── The worked example, section by section ──

#[test]
fn worked_example_section_1_growth() {
    let out = compute(
        &tutorial_financials(),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    // Endpoints: 1000 → 1464.1 over 2025−2021 = 4 years; ratio 1.4641 = 1.1^4 ⇒ exactly 10%.
    assert_close(
        out.growth.sales_cagr_pct,
        "10",
        "0.00000000000000000001",
        "sales CAGR",
    );
    assert_close(
        out.growth.eps_cagr_pct,
        "10",
        "0.00000000000000000001",
        "EPS CAGR",
    );
    assert_eq!(
        out.growth.quarterly_sales_change_pct,
        Some(d("25")),
        "(400 − 320) / 320 × 100 = 25 exactly"
    );
    assert_eq!(out.growth.quarterly_eps_change_pct, Some(d("25")));
    assert_eq!(
        out.growth.estimated_high_eps,
        Some(d("2.48832")),
        "the direct judgment must win over the derived projection"
    );
    assert_eq!(
        out.growth.estimated_low_eps,
        Some(d("1.40")),
        "low EPS is direct-only"
    );
}

/// E01-REQ-22 (ssg-1.7.0) — the projection starts from the trailing twelve months: on g01, five
/// years ahead at 10 % is 1.60 × 1.1^5 = 2.576816 (r1-naic: 2.58), not 1.4641 × 1.1^5 = 2.36.
#[test]
fn worked_example_derived_high_eps_when_no_direct_judgment() {
    let mut judgment = tutorial_judgment();
    judgment.estimated_high_eps = None;
    let out = compute(&tutorial_financials(), &judgment, &tutorial_observations());
    assert_eq!(
        out.growth.estimated_high_eps,
        Some(d("2.576816")),
        "derived: 1.60 × 1.1^5 (exact integer power)"
    );
    assert_eq!(
        out.growth.estimated_high_eps_source,
        Some(EstimateSource::JudgedGrowth)
    );
    let start = out.growth.eps_start.as_ref().unwrap();
    assert_eq!(start.basis, ProjectionStart::TrailingTwelveMonths);
    assert_eq!((start.value, start.year), (d("1.60"), 2025));
    assert_eq!(start.period_end.as_deref(), Some("2026-03-31"));
    assert_eq!(start.fallback, None);
    // E01-REQ-23 — the latest fiscal year and the trend line: both 1.4641 here (the line passes
    // through its last year), 1.4641 × 1.1^5 = 2.357947691.
    for option in [
        ProjectionStart::LatestFiscalYear,
        ProjectionStart::TrendLine,
    ] {
        judgment.projection_start = option;
        let out = compute(&tutorial_financials(), &judgment, &tutorial_observations());
        near(out.growth.estimated_high_eps, "2.357947691");
        assert_eq!(out.growth.eps_start.as_ref().unwrap().basis, option);
    }
}

/// The Handbook's example (O'Hara Cruises, p. 49): start 5.82, growth 10 %, high P/E 27.9 —
/// estimated high EPS 5.82 × 1.1^5 = 9.3732 (9.37), forecast high 27.9 × 9.3732 = 261.51 (the
/// Handbook prints 261.30, its software rounding in the background).
#[test]
fn the_handbook_example_starts_from_its_trailing_twelve_months() {
    let mut judgment = tutorial_judgment();
    judgment.estimated_high_eps = None;
    judgment.judged_avg_high_pe = Some(d("27.9"));
    let mut observations = tutorial_observations();
    observations.ttm_start = TtmForStart::Usable {
        value: d("5.82"),
        period_end: None,
    };
    let out = compute(&tutorial_financials(), &judgment, &observations);
    assert_eq!(out.growth.estimated_high_eps, Some(d("9.3731682")));
    assert_eq!(out.risk_reward.forecast_high, Some(d("261.51139278")));
}

/// E01-REQ-24 — the trailing twelve months cannot serve: the latest fiscal year, and why; that
/// year's EPS at zero or below gives no estimate, and why.
#[test]
fn the_latest_fiscal_year_stands_in_for_unusable_trailing_twelve_months() {
    let mut judgment = tutorial_judgment();
    judgment.estimated_high_eps = None;
    let cases = [
        (TtmForStart::Absent, StartFallback::NoTtm),
        (
            TtmForStart::Usable {
                value: d("-0.40"),
                period_end: None,
            },
            StartFallback::TtmNotPositive,
        ),
        (
            TtmForStart::Usable {
                value: Decimal::ZERO,
                period_end: None,
            },
            StartFallback::TtmNotPositive,
        ),
        (
            TtmForStart::OtherCurrency {
                ttm: "USD".to_string(),
                statements: "CHF".to_string(),
            },
            StartFallback::TtmOtherCurrency {
                ttm: "USD".to_string(),
                statements: "CHF".to_string(),
            },
        ),
        (
            TtmForStart::OlderThanLatestYear {
                period_end: "2025-09-30".to_string(),
            },
            StartFallback::TtmOlderThanLatestYear {
                period_end: "2025-09-30".to_string(),
            },
        ),
    ];
    for (ttm, reason) in cases {
        let mut observations = tutorial_observations();
        observations.ttm_start = ttm;
        let out = compute(&tutorial_financials(), &judgment, &observations);
        let start = out.growth.eps_start.as_ref().unwrap();
        assert_eq!(start.basis, ProjectionStart::LatestFiscalYear);
        assert_eq!(start.fallback.as_ref(), Some(&reason));
        assert_eq!(start.value, d("1.4641"));
    }
    // The story's fallback: no trailing twelve months, latest EPS 2.00, growth 8 %: 2.00 × 1.08^5.
    let mut financials = tutorial_financials();
    financials.years[4].eps = Some(d("2.00"));
    judgment.projected_eps_growth_pct = Some(d("8"));
    let mut observations = tutorial_observations();
    observations.ttm_start = TtmForStart::Absent;
    let out = compute(&financials, &judgment, &observations);
    assert_eq!(out.growth.estimated_high_eps, Some(d("2.9386561536")));
    // Latest EPS −1 too: no derived estimate, and the reason.
    financials.years[4].eps = Some(d("-1"));
    let out = compute(&financials, &judgment, &observations);
    assert_eq!(out.growth.estimated_high_eps, None);
    assert_eq!(
        out.growth.eps_start,
        Err(NoStart::LatestYearNotPositive {
            fallback: Some(StartFallback::NoTtm)
        })
    );
}

/// E01-REQ-25 — without a judged growth: the start × (1 + the line's growth)^5, proposed.
#[test]
fn the_proposal_grows_the_start_at_the_line_s_rate() {
    let mut judgment = tutorial_judgment();
    judgment.estimated_high_eps = None;
    judgment.projected_eps_growth_pct = None;
    let mut observations = tutorial_observations();
    observations.ttm_start = TtmForStart::Usable {
        value: d("1.74"),
        period_end: None,
    };
    let out = compute(&tutorial_financials(), &judgment, &observations);
    near(out.growth.estimated_high_eps, "2.8023");
    assert_eq!(
        out.growth.estimated_high_eps_source,
        Some(EstimateSource::Proposed)
    );
}

/// The g02-like series of story 7: sales 1 000 × 1.1^n from 2020, 1 610.51 in 2025, on their line.
fn sales_series() -> CanonicalFinancials {
    canonical(vec![
        //              sales      eps       high      low       div       ptp        bvps
        full_year(2020, "1000", "0.90", "18.00", "9.00", "0.27", "120", "4.50"),
        full_year(
            2021, "1100", "1.00", "20.00", "10.00", "0.30", "120", "5.00",
        ),
        full_year(
            2022, "1210", "1.10", "22.00", "11.00", "0.33", "121", "5.50",
        ),
        full_year(
            2023, "1331", "1.21", "24.20", "12.10", "0.363", "121", "6.05",
        ),
        full_year(
            2024, "1464.1", "1.331", "26.62", "13.31", "0.3993", "119.79", "6.655",
        ),
        full_year(
            2025, "1610.51", "1.4641", "29.282", "14.641", "0.43923", "117.128", "7.3205",
        ),
    ])
}

/// E01-REQ-30 (ssg-1.8.0) — the sales projection starts from the trailing twelve months of sales:
/// 420 + 430 + 440 + 450 = 1 740 to 30.09.2026, five years ahead at 10 % 1 740 × 1.1^5 =
/// 2 802.2874 (1 610.51 × 1.1^5 = 2 593.7424601 from the latest fiscal year or the line).
#[test]
fn sales_start_from_their_trailing_twelve_months() {
    let financials = sales_series();
    let mut observations = tutorial_observations();
    observations.ttm_sales_start = TtmForStart::Usable {
        value: d("1740"),
        period_end: Some("2026-09-30".to_string()),
    };
    let out = compute(&financials, &tutorial_judgment(), &observations);
    let start = out.growth.sales_start.as_ref().unwrap();
    assert_eq!(start.basis, ProjectionStart::TrailingTwelveMonths);
    assert_eq!((start.value, start.year), (d("1740"), 2025));
    assert_eq!(start.period_end.as_deref(), Some("2026-09-30"));
    assert_eq!(start.fallback, None);
    let horizon = 2025 + 5;
    assert_eq!(
        projected_from(start, d("10"), horizon),
        Some(d("2802.2874"))
    );
    // The line's growth is 10 % (the sales are on it): the proposal gives the same.
    near(out.growth.sales_cagr_pct, "10");
    let line_growth = out.growth.sales_cagr_pct.unwrap();
    near(projected_from(start, line_growth, horizon), "2802.2874");
    // The EPS start does not move: it has its own trailing twelve months.
    assert_eq!(out.growth.eps_start.as_ref().unwrap().value, d("1.60"));
    // E01-REQ-23 — the latest fiscal year and the trend line: 1 610.51 both times.
    let mut judgment = tutorial_judgment();
    for option in [
        ProjectionStart::LatestFiscalYear,
        ProjectionStart::TrendLine,
    ] {
        judgment.projection_start = option;
        let out = compute(&financials, &judgment, &observations);
        let start = out.growth.sales_start.as_ref().unwrap();
        assert_eq!(start.basis, option);
        near(Some(start.value), "1610.51");
        near(projected_from(start, d("10"), horizon), "2593.7424601");
    }
}

/// E01-REQ-32 — trailing twelve months of sales that cannot serve: the latest fiscal year's
/// sales, and why.
#[test]
fn the_latest_fiscal_year_stands_in_for_unusable_sales_twelve_months() {
    let cases = [
        (TtmForStart::Absent, StartFallback::NoTtm),
        (TtmForStart::PeriodToCheck, StartFallback::TtmPeriodToCheck),
        (
            TtmForStart::NotTwelveMonths,
            StartFallback::TtmNotTwelveMonths,
        ),
        (
            TtmForStart::Usable {
                value: d("-5"),
                period_end: None,
            },
            StartFallback::TtmNotPositive,
        ),
        (
            TtmForStart::OtherCurrency {
                ttm: "USD".to_string(),
                statements: "CHF".to_string(),
            },
            StartFallback::TtmOtherCurrency {
                ttm: "USD".to_string(),
                statements: "CHF".to_string(),
            },
        ),
        (
            TtmForStart::OlderThanLatestYear {
                period_end: "2025-09-30".to_string(),
            },
            StartFallback::TtmOlderThanLatestYear {
                period_end: "2025-09-30".to_string(),
            },
        ),
    ];
    for (ttm, fallback) in cases {
        let mut observations = tutorial_observations();
        observations.ttm_sales_start = ttm;
        let out = compute(&sales_series(), &tutorial_judgment(), &observations);
        let start = out.growth.sales_start.as_ref().unwrap();
        assert_eq!(start.basis, ProjectionStart::LatestFiscalYear);
        assert_eq!(start.value, d("1610.51"));
        assert_eq!(start.fallback, Some(fallback));
    }
}

/// E01-REQ-27 — a start a validation recorded wins over a new trailing twelve months.
#[test]
fn a_recorded_start_wins_over_new_trailing_twelve_months() {
    let mut judgment = tutorial_judgment();
    judgment.estimated_high_eps = None;
    let mut observations = tutorial_observations();
    observations.recorded_start = Some(StartPoint {
        basis: ProjectionStart::TrailingTwelveMonths,
        value: d("1.74"),
        year: 2025,
        period_end: Some("2025-12-31".to_string()),
        fallback: None,
        left_out: Vec::new(),
    });
    let out = compute(&tutorial_financials(), &judgment, &observations);
    assert_eq!(out.growth.estimated_high_eps, Some(d("2.8022874")));
}

/// The tutorial study with its last EPS at half its trend, and no high estimate.
fn weak_last_year() -> (CanonicalFinancials, JudgmentInputs) {
    let mut financials = tutorial_financials();
    financials.years[4].eps = Some(d("0.73205"));
    let mut judgment = tutorial_judgment();
    judgment.estimated_high_eps = None;
    (financials, judgment)
}

fn near(actual: Option<Decimal>, expected: &str) {
    assert_close(actual, expected, "0.0001", "by separate calculation");
}

/// The trend-line start (story 4's rule, an option from ssg-1.7.0): never from a weak latest EPS.
/// Line of 1, 1.1, 1.21, 1.331, 0.73205: growth −4.2394 %, value 0.9659 in 2025 (least squares on
/// the logarithms, calculated apart).
#[test]
fn a_projection_starts_on_the_line() {
    let (financials, mut judgment) = weak_last_year();
    judgment.projection_start = ProjectionStart::TrendLine;
    let out = compute(&financials, &judgment, &tutorial_observations());
    near(out.growth.eps_cagr_pct, "-4.2394");
    near(out.growth.estimated_high_eps, "1.5557"); // 0.9659 × 1.1^5, not 0.73205 × 1.1^5 = 1.1790
    near(out.growth.eps_gap_pct, "-24.2142");
}

/// E01-REQ-10/13 — without a judged growth, the line itself is extended, and only proposed.
#[test]
fn the_default_extends_the_line_and_is_marked_as_proposed() {
    let (financials, mut judgment) = weak_last_year();
    judgment.projection_start = ProjectionStart::TrendLine;
    judgment.projected_eps_growth_pct = None;
    let out = compute(&financials, &judgment, &tutorial_observations());
    near(out.growth.estimated_high_eps, "0.7778"); // 0.9659 × 0.957606^5
    assert_eq!(
        out.growth.estimated_high_eps_source,
        Some(EstimateSource::Proposed)
    );
    judgment.estimated_low_eps = None;
    let out = compute(&financials, &judgment, &tutorial_observations());
    assert_eq!(out.growth.estimated_low_eps, None);
    // An estimate entered by a member is never touched.
    judgment.estimated_high_eps = Some(d("2"));
    let out = compute(&financials, &judgment, &tutorial_observations());
    assert_eq!(out.growth.estimated_high_eps, Some(d("2")));
    assert_eq!(
        out.growth.estimated_high_eps_source,
        Some(EstimateSource::Entered)
    );
}

/// E01-REQ-11 — without the weak year the line is the 10 % one again; the horizon does not move:
/// 1.331 × 1.1^6 is the 2030 value, as 1.4641 × 1.1^5.
#[test]
fn an_excluded_latest_year_keeps_the_horizon() {
    let (financials, mut judgment) = weak_last_year();
    judgment.projection_start = ProjectionStart::TrendLine;
    judgment.excluded_years = vec![2025];
    let judged = compute(&financials, &judgment, &tutorial_observations());
    near(judged.growth.eps_cagr_pct, "10");
    near(judged.growth.estimated_high_eps, "2.3579");
    near(judged.growth.eps_gap_pct, "-50");
    judgment.projected_eps_growth_pct = None;
    let proposed = compute(&financials, &judgment, &tutorial_observations());
    near(proposed.growth.estimated_high_eps, "2.3579");
}

/// E01-REQ-12 — a kept loss gives its year as the reason, and nothing is projected, even at a
/// judged growth.
#[test]
fn a_loss_year_stops_every_projection_until_it_is_excluded() {
    let (mut financials, mut judgment) = weak_last_year();
    financials.years[1].eps = Some(d("-0.5"));
    let out = compute(&financials, &judgment, &tutorial_observations());
    assert_eq!(
        out.growth.eps_line,
        Err(NoTrendLine::NotPositive { year: 2022 })
    );
    assert_eq!(out.growth.estimated_high_eps, None);
    assert_eq!(out.growth.estimated_high_eps_source, None);
    assert!(out.growth.sales_line.is_ok(), "sales keep their own line");
    judgment.excluded_years = vec![2022];
    let out = compute(&financials, &judgment, &tutorial_observations());
    assert!(out.growth.estimated_high_eps.is_some());
}

#[test]
fn worked_example_section_2_management() {
    let out = compute(
        &tutorial_financials(),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    let m = &out.management;
    let ptp: Vec<Option<Decimal>> = m.per_year.iter().map(|y| y.ptp_pct).collect();
    assert_eq!(
        ptp,
        vec![
            Some(d("12")),
            Some(d("11")),
            Some(d("10")),
            Some(d("9")),
            Some(d("8"))
        ],
        "per-year PTP% = ptp/sales × 100"
    );
    // E01-REQ-18/19 (ssg-1.6.0): EPS ÷ mean of the book values at the end of the year before and
    // of the year; the first year has no year before. 0.2 × 1.1 ÷ 1.05 = 20.952380…%.
    assert_eq!(m.per_year[0].roe_pct, None, "2021 has no year before");
    for y in &m.per_year[1..] {
        assert_close(
            y.roe_pct,
            "20.95238095238095238095238095",
            "0.000000000000000001",
            "eps ÷ ((bvps/1.1 + bvps) / 2)",
        );
    }
    assert_eq!(m.avg_ptp_pct, Some(d("10")), "(12+11+10+9+8)/5");
    assert_close(
        m.avg_roe_pct,
        "20.95238095238095238095238095",
        "0.000000000000000001",
        "the four years with a year before",
    );
    assert_eq!(
        (m.ptp_avg_years, m.roe_avg_years),
        (5, 4),
        "the ROE average runs over the four years that have one"
    );
    assert_eq!(m.latest_ptp_pct, Some(d("8")));
    assert_eq!(
        m.ptp_trend,
        Some(steadyinvest_core::ssg::Trend::Down),
        "latest 8 vs avg 10: −20 %, beyond the 2 % band"
    );
    assert_eq!(
        m.roe_trend,
        Some(steadyinvest_core::ssg::Trend::Even),
        "latest == avg"
    );
}

#[test]
fn worked_example_section_3_valuation() {
    let out = compute(
        &tutorial_financials(),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    let v = &out.valuation;
    assert_eq!(v.per_year.len(), 5);
    for y in &v.per_year {
        assert_eq!(y.high_pe, Some(d("20")), "year {}: high/eps", y.year);
        assert_eq!(y.low_pe, Some(d("10")), "year {}: low/eps", y.year);
        assert_eq!(
            y.payout_pct,
            Some(d("30")),
            "year {}: div/eps × 100",
            y.year
        );
        assert_eq!(
            y.high_yield_pct,
            Some(d("3")),
            "year {}: div/low × 100",
            y.year
        );
    }
    assert_eq!(v.avg_high_pe, Some(d("20")));
    assert_eq!(v.avg_low_pe, Some(d("10")));
    assert_eq!(v.avg_pe, Some(d("15")), "(20 + 10) / 2");
    assert_eq!(v.avg_payout_pct, Some(d("30")));
    assert_eq!(v.avg_high_yield_pct, Some(d("3")));
    assert_eq!(
        v.avg_low_price,
        Some(d("12.2102")),
        "(10 + 11 + 12.1 + 13.31 + 14.641) / 5 = 61.051 / 5"
    );
    assert_eq!(v.ttm_eps, Some(d("1.60")), "as observed");
    assert_eq!(v.current_pe, Some(d("11.25")), "18 / 1.60");
    assert_eq!(v.relative_value_pct, Some(d("75")), "11.25 / 15 × 100");
}

#[test]
fn worked_example_section_4_risk_reward() {
    let out = compute(
        &tutorial_financials(),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    let r = &out.risk_reward;
    assert_eq!(r.forecast_high, Some(d("44.78976")), "18 × 2.48832");
    assert_eq!(r.forecast_low, Some(d("12.6")), "option (a): 9 × 1.40");
    let zones = r.zones.as_ref().expect("positive range 32.18976");
    assert_eq!(zones.buy_top, d("20.64744"), "12.6 + 32.18976/4");
    assert_eq!(zones.neutral_top, d("36.74232"), "44.78976 − 8.04744");
    assert_eq!(
        r.present_price_zone,
        Some(Zone::Buy),
        "18 ∈ [12.6, 20.64744]"
    );
    match r.upside_downside {
        UpsideDownside::Ratio(ud) => {
            // (44.78976 − 18) / (18 − 12.6) = 26.78976 / 5.4 = 4.96106̄ (non-terminating).
            let diff = (ud - d("4.961066666666666666666666667")).abs();
            assert!(
                diff <= d("0.000000000000000001"),
                "U/D: got {ud} (diff {diff})"
            );
        }
        ref other => panic!("U/D must be a measured ratio, got {other:?}"),
    }
}

#[test]
fn worked_example_section_5_returns() {
    let out = compute(
        &tutorial_financials(),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    let r = &out.returns;
    assert_eq!(r.present_yield_pct, Some(d("2.5")), "0.45 / 18 × 100");
    assert_eq!(
        r.yield_payout_pct,
        Some(d("30")),
        "the average payout of §3"
    );
    assert_eq!(
        r.yield_high_pe,
        Some(d("18")),
        "the judged average high P/E"
    );
    assert_close(
        r.avg_yield_pct,
        "1.666666666666666666666666667",
        "0.000000000000000001",
        "30 / 18 (E01-REQ-17, Handbook p. 56-57; non-terminating)",
    );
    assert_eq!(
        r.projected_appreciation_pct,
        Some(d("148.832")),
        "26.78976 / 18 × 100"
    );
    // (44.78976/18)^(1/5) = 2.48832^0.2 = 1.2 exactly ⇒ 20% annualised, + avg yield.
    assert_close(
        r.projected_annualized_appreciation_pct,
        "20",
        "0.000000000000001",
        "annualised appreciation term alone (issue #189 exposure)",
    );
    assert_close(
        r.projected_total_annualized_return_pct,
        "21.666666666666666666666666667",
        "0.000000000000001",
        "20% annualised appreciation + 1.6666…% average yield",
    );
}

/// Issue #189: a no-dividend payer with an ABSENT dividend history (cells empty, not 0). The
/// yield chain is honestly unknown ⇒ the total stays withheld (absence ≠ 0), but the annualised
/// appreciation term — computable from prices and judgment alone — is exposed on its own so the
/// display side can show an appreciation-only potential.
#[test]
fn absent_dividend_history_withholds_total_but_exposes_annualized_appreciation() {
    // The tutorial years with the dividend cells (and PTP/BVPS) left ABSENT — not 0.
    let no_div_year = |year: i32, sales: &str, eps: &str, high: &str, low: &str| {
        let mut y = RawYear::empty(year);
        y.sales = amt(sales);
        y.eps = amt(eps);
        y.high_price = amt(high);
        y.low_price = amt(low);
        y
    };
    let financials = canonical(vec![
        no_div_year(2021, "1000", "1.00", "20.00", "10.00"),
        no_div_year(2022, "1100", "1.10", "22.00", "11.00"),
        no_div_year(2023, "1210", "1.21", "24.20", "12.10"),
        no_div_year(2024, "1331", "1.331", "26.62", "13.31"),
        no_div_year(2025, "1464.1", "1.4641", "29.282", "14.641"),
    ]);
    let mut judgment = tutorial_judgment();
    judgment.present_full_year_dividend = None;
    let out = compute(&financials, &judgment, &tutorial_observations());
    let r = &out.returns;
    assert_eq!(r.yield_payout_pct, None, "payout unknown");
    assert_eq!(r.avg_yield_pct, None, "yield term honestly unknown");
    assert_eq!(
        r.projected_total_annualized_return_pct, None,
        "total withheld: absence ≠ 0"
    );
    assert_close(
        r.projected_annualized_appreciation_pct,
        "20",
        "0.000000000000001",
        "appreciation term computable without any dividend data",
    );
    assert_close(
        r.appreciation_only_potential(),
        "20",
        "0.000000000000001",
        "judged high P/E + only the payout missing ⇒ the appreciation-only fallback applies",
    );

    // ssg-1.6.0: the yield no longer needs a judged EPS growth, so without it the total stays
    // known while the high EPS is typed.
    let mut no_growth = tutorial_judgment();
    no_growth.projected_eps_growth_pct = None;
    let out = compute(&tutorial_financials(), &no_growth, &tutorial_observations());
    assert!(out.returns.projected_total_annualized_return_pct.is_some());

    // Counter-case: the yield is unknown for a judgment reason (the judged average high P/E is
    // missing or not above zero), so the appreciation-only fallback must NOT apply — an
    // incomplete judgment keeps reading as unknown, even beside a known appreciation.
    let mut incomplete = r.clone();
    incomplete.yield_high_pe = None;
    assert_eq!(incomplete.appreciation_only_potential(), None);
    incomplete.yield_high_pe = Some(d("0"));
    assert_eq!(incomplete.appreciation_only_potential(), None);
    let mut no_pe = tutorial_judgment();
    no_pe.judged_avg_high_pe = None;
    let out = compute(&tutorial_financials(), &no_pe, &tutorial_observations());
    assert_eq!(
        out.returns.avg_yield_pct, None,
        "no judged high P/E ⇒ no yield"
    );
    assert_eq!(out.returns.projected_total_annualized_return_pct, None);
    assert_eq!(
        out.returns.appreciation_only_potential(),
        None,
        "incomplete judgment ⇒ no appreciation-only fallback"
    );
}

#[test]
fn worked_example_flags_findings_confidence_verdict() {
    let out = compute(
        &tutorial_financials(),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    assert_eq!(
        out.quality_flags,
        vec![QualityFlagKey::PtpTrendDeclining],
        "only the declining PTP trend fires: ROE 20 ≥ 10, equal CAGRs do not lag, \
         judged P/E 18 ≤ 20, U/D 4.96 in [3, 15], relative value 75 < 100"
    );
    assert_eq!(
        out.findings,
        vec![],
        "a coherent study raises no plausibility findings"
    );
    assert!(!out.low_confidence, "5 usable years is full confidence");
    let v = &out.verdict_facts;
    assert_eq!(v.present_price_zone, Some(Zone::Buy));
    assert_eq!(v.ud_at_or_above_target, CriterionFact::Met, "4.96 ≥ 3.0");
    assert_eq!(
        v.relative_value_below_ceiling,
        CriterionFact::Met,
        "75 < 100"
    );
    assert_eq!(v.present_price_in_buy_zone, CriterionFact::Met);
    assert_eq!(
        v.appreciation_at_or_above_double,
        CriterionFact::Met,
        "148.832 ≥ 100"
    );
    assert!(v.quality_value_candidate, "all four criteria are Met");
}

// ── Spec §9 degenerate-input table — each engine row ──

/// Row 1: U/D denominator ≤ 0. Equality (`current == forecast_low`) is allowed by the §4
/// constraint ⇒ Undefined but NO finding; strictly below ⇒ Unknown + `low_price_above_current`.
#[test]
fn s9_ud_denominator_nonpositive_is_undefined_not_a_number() {
    let financials = tutorial_financials();
    let judgment = tutorial_judgment();

    let mut at_low = tutorial_observations();
    at_low.current_price = Some(d("12.6")); // == forecast_low
    let out = compute(&financials, &judgment, &at_low);
    assert_eq!(out.risk_reward.upside_downside, UpsideDownside::Undefined);
    assert!(
        out.findings.is_empty(),
        "equality satisfies the §4 constraint — no finding: {:?}",
        out.findings
    );
    assert_eq!(
        out.verdict_facts.ud_at_or_above_target,
        CriterionFact::Met,
        "ssg-1.3.0 (décision Guy H): an undefined U/D — no downside left — meets ≥ 3 (∞ ≥ 3)"
    );
    assert!(
        !out.quality_flags.contains(&QualityFlagKey::UdBelowTarget)
            && !out.quality_flags.contains(&QualityFlagKey::UdExtreme),
        "U/D flags are never raised on an undefined ratio: {:?}",
        out.quality_flags
    );

    let mut below_low = tutorial_observations();
    below_low.current_price = Some(d("12.5")); // < forecast_low
    let out = compute(&financials, &judgment, &below_low);
    assert_eq!(
        out.risk_reward.price_position,
        Some(PricePosition::ForecastToReview)
    );
    assert_eq!(out.risk_reward.upside_downside, UpsideDownside::Unknown);
    assert!(
        out.findings.contains(&CalcFinding {
            key: PlausibilityKey::LowPriceAboveCurrent,
            year: None,
            context: "forecast_low",
        }),
        "current strictly below the selected forecast low must raise the finding: {:?}",
        out.findings
    );
    assert_eq!(
        out.risk_reward.present_price_zone, None,
        "a price below the range has no zone"
    );
    assert_eq!(
        out.verdict_facts.ud_at_or_above_target,
        CriterionFact::Unmet,
        "strictly below the forecast low the forecast is to review (owner, 2026-12-16)"
    );
    assert_no_favourable_criterion(&out);
}

fn assert_no_favourable_criterion(out: &SsgOutputs) {
    let v = &out.verdict_facts;
    for c in [
        v.ud_at_or_above_target,
        v.relative_value_below_ceiling,
        v.present_price_in_buy_zone,
        v.appreciation_at_or_above_double,
    ] {
        assert_ne!(c, CriterionFact::Met, "{v:?}");
    }
    assert!(!v.quality_value_candidate);
}

/// E01-REQ-08 — just above the forecast high: beyond the Sell zone, nothing favourable, even with a
/// relative value below 100 (a trailing EPS of 10 gives a P/E of 4.5). At the high: still Sell.
#[test]
fn a_price_above_the_forecast_high_is_beyond_the_sell_zone() {
    let at = |price: &str| {
        let mut observations = tutorial_observations();
        observations.current_price = Some(d(price));
        observations.ttm_eps = Some(d("10"));
        compute(&tutorial_financials(), &tutorial_judgment(), &observations)
    };
    let above = at("44.78977");
    assert_eq!(
        above.risk_reward.price_position,
        Some(PricePosition::BeyondSellZone)
    );
    assert_eq!(above.risk_reward.present_price_zone, None);
    assert!(above.valuation.relative_value_pct.unwrap() < d("100"));
    assert_no_favourable_criterion(&above);

    let high = at("44.78976");
    assert_eq!(high.risk_reward.present_price_zone, Some(Zone::Sell));
    assert_eq!(
        high.risk_reward.price_position,
        Some(PricePosition::InRange)
    );
}

/// The criteria whose figures are known say why they are not favourable: the price, not a missing
/// input.
#[test]
fn a_known_figure_outside_the_range_is_withheld_not_unknown() {
    let mut below = tutorial_observations();
    below.current_price = Some(d("12.5"));
    let v = compute(&tutorial_financials(), &tutorial_judgment(), &below).verdict_facts;
    assert_eq!(
        v.relative_value_below_ceiling,
        CriterionFact::WithheldOutsideRange
    );
    assert_eq!(
        v.appreciation_at_or_above_double,
        CriterionFact::WithheldOutsideRange
    );
    assert_eq!(v.present_price_in_buy_zone, CriterionFact::Unmet);
}

/// The position when one forecast price is missing, and in an inverted range.
#[test]
fn the_price_position_needs_only_the_forecast_price_it_is_beyond() {
    let position = |judgment: &JudgmentInputs, price: &str| {
        let mut observations = tutorial_observations();
        observations.current_price = Some(d(price));
        compute(&tutorial_financials(), judgment, &observations)
            .risk_reward
            .price_position
    };
    let mut no_high = tutorial_judgment();
    no_high.judged_avg_high_pe = None;
    assert_eq!(
        position(&no_high, "12.5"),
        Some(PricePosition::ForecastToReview)
    );
    assert_eq!(position(&no_high, "13"), None, "above the low: unknown");
    let mut no_low = tutorial_judgment();
    no_low.judged_avg_low_pe = None;
    assert_eq!(position(&no_low, "45"), Some(PricePosition::BeyondSellZone));
    assert_eq!(position(&no_low, "44"), None);
    // High 12.4416 below low 12.6: no price is « beyond » a degenerate high.
    let mut inverted = tutorial_judgment();
    inverted.judged_avg_high_pe = Some(d("5"));
    assert_eq!(position(&inverted, "18"), None);
    assert_eq!(
        position(&inverted, "12"),
        Some(PricePosition::ForecastToReview)
    );
}

/// The price of the year with the highest yield, with that year's dividend: exactly the low.
#[test]
fn a_dividend_supported_low_equal_to_the_price_is_the_buy_zone() {
    for low in ["10.07", "10.14", "9.99", "11.01"] {
        let mut financials = tutorial_financials();
        for year in &mut financials.years {
            year.dividend_per_share = Some(d("0.1"));
        }
        financials.years[2].low_price = Some(d(low));
        financials.years[2].dividend_per_share = Some(d("0.45"));
        let mut judgment = tutorial_judgment();
        judgment.forecast_low_option = ForecastLowOption::DividendSupported;
        judgment.present_full_year_dividend = Some(d("0.45"));
        let mut observations = tutorial_observations();
        observations.current_price = Some(d(low));
        let out = compute(&financials, &judgment, &observations);
        assert_eq!(out.risk_reward.forecast_low, Some(d(low)));
        assert_eq!(out.risk_reward.present_price_zone, Some(Zone::Buy));
        assert_eq!(out.risk_reward.upside_downside, UpsideDownside::Undefined);
    }
}

/// E01-REQ-09 — yields from 2 % to 4 %, dividend 0.45: 0.45 ÷ 4 % = 11.25, not 0.45 ÷ 3 % = 15.
#[test]
fn the_dividend_supported_low_uses_the_highest_yield() {
    let mut financials = tutorial_financials();
    // Dividend ÷ low price: 2 %, 3 %, 4 %, 3 %, 3 %.
    for (year, dividend) in financials
        .years
        .iter_mut()
        .zip(["0.2", "0.33", "0.484", "0.3993", "0.43923"])
    {
        let cell = year.dividend_per_share.as_mut().expect("a full year");
        *cell = d(dividend);
    }
    let out = compute(&financials, &tutorial_judgment(), &tutorial_observations());
    assert_eq!(out.valuation.avg_high_yield_pct, Some(d("3")));
    assert_eq!(out.valuation.highest_yield_pct, Some(d("4")));
    assert_eq!(
        out.risk_reward.low_candidates.dividend_supported,
        Some(d("11.25"))
    );
}

/// ssg-1.3.0 (décision Guy H, 2026-10-03) — a full verdict example: the tutorial study priced
/// exactly AT its forecast low (12.6). The U/D is undefined (no downside left), its criterion is
/// MET, the price sits at the bottom of the Buy zone, relative value is below 100 and the
/// appreciation to the forecast high (44.79) is ≈ +255 %: every criterion is met, so the study
/// is a quality-and-value candidate — under ssg-1.2.0 the withheld U/D criterion kept it from
/// being one.
#[test]
fn undefined_ud_at_the_forecast_low_completes_a_candidate_verdict() {
    let mut at_low = tutorial_observations();
    at_low.current_price = Some(d("12.6"));
    let out = compute(&tutorial_financials(), &tutorial_judgment(), &at_low);
    assert_eq!(out.risk_reward.upside_downside, UpsideDownside::Undefined);
    let v = &out.verdict_facts;
    assert_eq!(v.present_price_zone, Some(Zone::Buy));
    assert_eq!(v.ud_at_or_above_target, CriterionFact::Met);
    assert_eq!(v.relative_value_below_ceiling, CriterionFact::Met);
    assert_eq!(v.present_price_in_buy_zone, CriterionFact::Met);
    assert_eq!(v.appreciation_at_or_above_double, CriterionFact::Met);
    assert!(v.quality_value_candidate, "all four criteria are Met");
}

/// E01-REQ-13 — every gate said green by the caller, and still no full verdict: the high estimate is
/// the engine's own. The same study with the member's value is full.
#[test]
fn a_proposed_estimate_is_never_validated_whatever_the_gates_say() {
    use steadyinvest_core::verdict::{GateState, InputGates, StudySnapshot, Verdict, YearGates};
    let gates = || {
        let years = (2021..=2025).map(|y| YearGates::new(y, [GateState::ValidatedFresh; 4]));
        InputGates::new(years.collect(), [GateState::ValidatedFresh; 5])
    };
    let mut judgment = tutorial_judgment();
    let snapshot = |j: &JudgmentInputs| {
        StudySnapshot::new(&tutorial_financials(), j, &tutorial_observations(), gates())
    };
    assert!(matches!(snapshot(&judgment).verdict(), Verdict::Full(_)));
    judgment.estimated_high_eps = None;
    judgment.projected_eps_growth_pct = None;
    let proposed = snapshot(&judgment);
    assert!(matches!(proposed.verdict(), Verdict::Provisional(_)));
    assert_eq!(
        proposed.gates().judgment_gate("estimated_high_eps"),
        Some(GateState::Proposed)
    );
    assert_eq!(proposed.verdict().open_gates().len(), 1);
}

/// An UNKNOWN U/D (missing input — here no current price) keeps the criterion withheld: the
/// ssg-1.3.0 rule is about the undefined ratio only.
#[test]
fn unknown_ud_still_withholds_the_criterion() {
    let mut observations = tutorial_observations();
    observations.current_price = None;
    let out = compute(&tutorial_financials(), &tutorial_judgment(), &observations);
    assert_eq!(out.risk_reward.upside_downside, UpsideDownside::Unknown);
    assert_eq!(
        out.verdict_facts.ud_at_or_above_target,
        CriterionFact::UnmetByInsufficiency
    );
    assert!(!out.verdict_facts.quality_value_candidate);
}

/// Row 2: CAGR base ≤ 0 or sign-crossing ⇒ unknown, never 0; `eps_lags_sales` is then never
/// raised (one CAGR unknown is not a comparison result).
#[test]
fn s9_cagr_degenerate_bases_are_unknown_and_raise_no_flag() {
    // First usable year has negative EPS (sign-crossing to +1.4641): EPS CAGR unknown.
    let mut years = vec![
        full_year(
            2021, "1000", "-1.00", "20.00", "10.00", "0.30", "120", "5.00",
        ),
        full_year(
            2022, "1100", "1.10", "22.00", "11.00", "0.33", "121", "5.50",
        ),
        full_year(
            2023, "1210", "1.21", "24.20", "12.10", "0.363", "121", "6.05",
        ),
        full_year(
            2024, "1331", "1.331", "26.62", "13.31", "0.3993", "119.79", "6.655",
        ),
        full_year(
            2025, "1464.1", "1.4641", "29.282", "14.641", "0.43923", "117.128", "7.3205",
        ),
    ];
    let out = compute(
        &canonical(years.clone()),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    assert_eq!(
        out.growth.eps_cagr_pct, None,
        "sign-crossing start ⇒ unknown, never 0"
    );
    assert_close(
        out.growth.sales_cagr_pct,
        "10",
        "0.00000000000000000001",
        "sales CAGR",
    );
    assert!(
        !out.quality_flags.contains(&QualityFlagKey::EpsLagsSales),
        "eps_lags_sales must not be raised when a CAGR is unknown: {:?}",
        out.quality_flags
    );

    // n = 0: a single usable year has no span.
    years.truncate(1);
    years[0].eps = amt("1.00");
    let out = compute(
        &canonical(years),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    assert_eq!(out.growth.sales_cagr_pct, None, "n = 0 ⇒ unknown");
    assert_eq!(out.growth.eps_cagr_pct, None);
}

/// Row 3: TTM EPS ≤ 0 ⇒ current P/E, relative value and `relative_value_high` ALL unknown;
/// the relative-value criterion is unmet-by-insufficiency.
#[test]
fn s9_nonpositive_ttm_eps_makes_current_pe_and_relative_value_unknown() {
    let mut observations = tutorial_observations();
    observations.ttm_eps = Some(d("-0.40"));
    let out = compute(&tutorial_financials(), &tutorial_judgment(), &observations);
    assert_eq!(
        out.valuation.ttm_eps,
        Some(d("-0.40")),
        "the value itself is reported"
    );
    assert_eq!(
        out.valuation.current_pe, None,
        "TTM ≤ 0 ⇒ current P/E unknown"
    );
    assert_eq!(out.valuation.relative_value_pct, None);
    assert!(
        !out.quality_flags
            .contains(&QualityFlagKey::RelativeValueHigh),
        "unknown is not ≥ 100 — the flag must not be raised: {:?}",
        out.quality_flags
    );
    assert_eq!(
        out.verdict_facts.relative_value_below_ceiling,
        CriterionFact::UnmetByInsufficiency
    );
    assert!(
        out.findings.contains(&CalcFinding {
            key: PlausibilityKey::NegativeOrZeroDenominator,
            year: None,
            context: "ttm_eps",
        }),
        "a non-positive TTM denominator is flagged: {:?}",
        out.findings
    );
    assert!(
        !out.verdict_facts.quality_value_candidate,
        "an insufficient criterion can never make a candidate"
    );
}

/// Rows 4 & 5: per-year EPS ≤ 0 / book value ≤ 0 ⇒ that year's ratios unknown
/// (`negative_or_zero_denominator`), excluded from the 5-yr averages.
#[test]
fn s9_per_year_nonpositive_denominators_are_excluded_from_averages() {
    // 2023 has EPS = −1.21 (still a usable year: the field is present) and bvps = 0.
    let years = vec![
        full_year(
            2021, "1000", "1.00", "20.00", "10.00", "0.30", "120", "5.00",
        ),
        full_year(
            2022, "1100", "1.10", "22.00", "11.00", "0.33", "121", "5.50",
        ),
        full_year(2023, "1210", "-1.21", "24.20", "12.10", "0.363", "121", "0"),
        full_year(
            2024, "1331", "1.331", "26.62", "13.31", "0.3993", "119.79", "6.655",
        ),
        full_year(
            2025, "1464.1", "1.4641", "29.282", "14.641", "0.43923", "117.128", "7.3205",
        ),
    ];
    let out = compute(
        &canonical(years),
        &tutorial_judgment(),
        &tutorial_observations(),
    );

    let y2023 = out
        .valuation
        .per_year
        .iter()
        .find(|y| y.year == 2023)
        .expect("2023 is usable (all load-bearing fields present)");
    assert_eq!(y2023.high_pe, None, "EPS ≤ 0 ⇒ P/Es unknown");
    assert_eq!(y2023.low_pe, None);
    assert_eq!(y2023.payout_pct, None, "EPS ≤ 0 ⇒ payout unknown");
    assert_eq!(
        out.valuation.avg_high_pe,
        Some(d("20")),
        "2023 is excluded: the other four years all have high P/E 20"
    );
    assert_eq!(out.valuation.avg_low_pe, Some(d("10")));
    assert_eq!(out.valuation.avg_payout_pct, Some(d("30")));

    let roe_2023 = out
        .management
        .per_year
        .iter()
        .find(|y| y.year == 2023)
        .expect("2023 present in per-year ratios");
    assert_eq!(roe_2023.roe_pct, None, "book value ≤ 0 ⇒ ROE unknown");
    // ssg-1.6.0: 2024's year before has a book value of 0, so 2024 has no ROE either, and 2021
    // has no year before; 2022 and 2025 give 0.2 × 1.1 ÷ 1.05 each.
    let roe_2024 = out
        .management
        .per_year
        .iter()
        .find(|y| y.year == 2024)
        .unwrap();
    assert_eq!(
        roe_2024.roe_pct, None,
        "the year before's book value ≤ 0 ⇒ ROE unknown"
    );
    assert_close(
        out.management.avg_roe_pct,
        "20.95238095238095238095238095",
        "0.000000000000000001",
        "2021, 2023 and 2024 excluded from the ROE average",
    );
    assert_eq!(
        out.management.roe_avg_years, 2,
        "the ROE average says it runs over two years, not five (G1, #237)"
    );
    assert_eq!(
        out.findings
            .iter()
            .filter(|f| f.context == "book_value_per_share")
            .count(),
        1,
        "the book value of 2023 is found once: {:?}",
        out.findings
    );

    let finding = |context: &'static str| CalcFinding {
        key: PlausibilityKey::NegativeOrZeroDenominator,
        year: Some(2023),
        context,
    };
    for context in ["eps", "book_value_per_share"] {
        assert!(
            out.findings.contains(&finding(context)),
            "missing {context} finding for 2023: {:?}",
            out.findings
        );
    }
}

/// Row 7: forecast-low option (d) with a highest yield ≤ 0 or unknown is NOT selectable.
#[test]
fn s9_dividend_supported_option_needs_a_positive_highest_yield() {
    let mut judgment = tutorial_judgment();
    judgment.forecast_low_option = ForecastLowOption::DividendSupported;

    // Zero dividends across the window ⇒ highest yield = 0 ⇒ not selectable.
    let zero_dividends = canonical(vec![
        full_year(2021, "1000", "1.00", "20.00", "10.00", "0", "120", "5.00"),
        full_year(2022, "1100", "1.10", "22.00", "11.00", "0", "121", "5.50"),
        full_year(2023, "1210", "1.21", "24.20", "12.10", "0", "121", "6.05"),
        full_year(
            2024, "1331", "1.331", "26.62", "13.31", "0", "119.79", "6.655",
        ),
        full_year(
            2025, "1464.1", "1.4641", "29.282", "14.641", "0", "117.128", "7.3205",
        ),
    ]);
    let out = compute(&zero_dividends, &judgment, &tutorial_observations());
    assert_eq!(out.valuation.avg_high_yield_pct, Some(d("0")));
    assert_eq!(out.valuation.highest_yield_pct, Some(d("0")));
    assert_eq!(
        out.risk_reward.forecast_low, None,
        "option (d) with yield ≤ 0 must degrade to unknown, never divide"
    );
    assert_eq!(out.risk_reward.zones, None);
    assert_eq!(out.risk_reward.upside_downside, UpsideDownside::Unknown);

    // The happy path of option (d): the tutorial highest yield is 3% ⇒ 0.45 / 0.03 = 15.
    let out = compute(&tutorial_financials(), &judgment, &tutorial_observations());
    assert_eq!(
        out.risk_reward.forecast_low,
        Some(d("15")),
        "0.45 / (3/100)"
    );
}

/// Degenerate range (`forecast_high ≤ forecast_low`) ⇒ zones and U/D unknown — never
/// inverted bands (AC 5).
#[test]
fn degenerate_forecast_range_yields_no_zones_and_unknown_ud() {
    let mut judgment = tutorial_judgment();
    judgment.judged_avg_high_pe = Some(d("5")); // forecast high = 5 × 2.48832 = 12.4416 < 12.6
    let out = compute(&tutorial_financials(), &judgment, &tutorial_observations());
    assert_eq!(out.risk_reward.forecast_high, Some(d("12.4416")));
    assert_eq!(out.risk_reward.forecast_low, Some(d("12.6")));
    assert_eq!(out.risk_reward.zones, None, "never inverted bands");
    assert_eq!(out.risk_reward.present_price_zone, None);
    assert_eq!(out.risk_reward.upside_downside, UpsideDownside::Unknown);
    assert_eq!(
        out.verdict_facts.present_price_in_buy_zone,
        CriterionFact::UnmetByInsufficiency
    );
    assert_eq!(
        out.verdict_facts.ud_at_or_above_target,
        CriterionFact::UnmetByInsufficiency,
        "a degenerate range is an unknown U/D: the criterion stays withheld"
    );
}

/// AC 6 gate (recorded interpretation): `current_price ≤ 0` ⇒ every §5 output that depends on the
/// price is unknown; the average yield does not depend on it (ssg-1.6.0).
#[test]
fn nonpositive_current_price_makes_all_section_5_outputs_unknown() {
    let mut observations = tutorial_observations();
    observations.current_price = Some(d("0"));
    let out = compute(&tutorial_financials(), &tutorial_judgment(), &observations);
    let r = &out.returns;
    assert_eq!(
        (
            r.present_yield_pct,
            r.projected_appreciation_pct,
            r.projected_annualized_appreciation_pct,
            r.projected_total_annualized_return_pct,
        ),
        (None, None, None, None),
        "current_price ≤ 0 gates the §5 outputs of the price to unknown"
    );
    assert!(
        r.avg_yield_pct.is_some(),
        "payout ÷ judged high P/E needs no price"
    );
}

/// Out-of-range present price (above forecast high) ⇒ zone unknown, no finding (the §4
/// constraint binds only the LOW side).
#[test]
fn present_price_above_forecast_high_has_no_zone() {
    let mut observations = tutorial_observations();
    observations.current_price = Some(d("50")); // > forecast high 44.78976
    let out = compute(&tutorial_financials(), &tutorial_judgment(), &observations);
    assert_eq!(out.risk_reward.present_price_zone, None);
    assert!(
        !out.findings
            .iter()
            .any(|f| f.key == PlausibilityKey::LowPriceAboveCurrent),
        "no low-side violation here: {:?}",
        out.findings
    );
    match out.risk_reward.upside_downside {
        UpsideDownside::Ratio(ud) => assert!(
            ud < Decimal::ZERO,
            "above the range the upside is negative, got {ud}"
        ),
        ref other => panic!("U/D is still measurable above the range, got {other:?}"),
    }
}

// ── Boundary comparators (spec §7: normative operators) ──

#[test]
fn boundary_projected_high_pe_flags_are_strict() {
    let financials = tutorial_financials();
    let observations = tutorial_observations();
    let with_pe = |pe: &str| {
        let mut j = tutorial_judgment();
        j.judged_avg_high_pe = Some(d(pe));
        compute(&financials, &j, &observations).quality_flags
    };
    let flags20 = with_pe("20");
    assert!(
        !flags20.contains(&QualityFlagKey::ProjectedHighPeAggressive),
        "> 20 excludes exactly 20: {flags20:?}"
    );
    let flags_above_20 = with_pe("20.01");
    assert!(flags_above_20.contains(&QualityFlagKey::ProjectedHighPeAggressive));
    assert!(!flags_above_20.contains(&QualityFlagKey::ProjectedHighPeImplausible));
    let flags25 = with_pe("25");
    assert!(
        !flags25.contains(&QualityFlagKey::ProjectedHighPeImplausible),
        "> 25 excludes exactly 25: {flags25:?}"
    );
    let flags_above_25 = with_pe("25.01");
    assert!(
        flags_above_25.contains(&QualityFlagKey::ProjectedHighPeAggressive)
            && flags_above_25.contains(&QualityFlagKey::ProjectedHighPeImplausible),
        "both rows fire above 25 (independent catalog rows): {flags_above_25:?}"
    );
}

#[test]
fn boundary_ud_target_and_extreme() {
    let financials = tutorial_financials();
    let judgment = tutorial_judgment();
    // forecast_low = 12.6, forecast_high = 44.78976 (range 32.18976).
    let with_price = |price: &str| {
        let mut o = tutorial_observations();
        o.current_price = Some(d(price));
        compute(&financials, &judgment, &o)
    };
    // U/D = 3 exactly: (44.78976 − c) / (c − 12.6) = 3 ⇒ c = (44.78976 + 3×12.6)/4 = 20.64744.
    let out = with_price("20.64744");
    assert_eq!(
        out.risk_reward.upside_downside,
        UpsideDownside::Ratio(d("3")),
        "constructed for U/D exactly 3"
    );
    assert!(
        !out.quality_flags.contains(&QualityFlagKey::UdBelowTarget),
        "< 3.0 is strict — exactly 3.0 is not below target: {:?}",
        out.quality_flags
    );
    assert_eq!(
        out.verdict_facts.ud_at_or_above_target,
        CriterionFact::Met,
        "≥ 3.0 includes exactly 3.0"
    );
    // U/D = 15 exactly: c = (44.78976 + 15×12.6)/16 = 14.61186.
    let out = with_price("14.61186");
    assert_eq!(
        out.risk_reward.upside_downside,
        UpsideDownside::Ratio(d("15"))
    );
    assert!(
        !out.quality_flags.contains(&QualityFlagKey::UdExtreme),
        "> 15.0 is strict — exactly 15.0 is not extreme: {:?}",
        out.quality_flags
    );
    // Just inside the low end pushes U/D above 15.
    let out = with_price("14.5");
    match out.risk_reward.upside_downside {
        UpsideDownside::Ratio(ud) => {
            assert!(ud > d("15"), "got {ud}");
            assert!(out.quality_flags.contains(&QualityFlagKey::UdExtreme));
        }
        ref other => panic!("expected a ratio, got {other:?}"),
    }
}

#[test]
fn boundary_relative_value_ceiling_is_ge_for_flag_and_lt_for_criterion() {
    let financials = tutorial_financials();
    let mut observations = tutorial_observations();
    observations.current_price = Some(d("24")); // current P/E 15 ⇒ relative value exactly 100
    let out = compute(&financials, &tutorial_judgment(), &observations);
    assert_eq!(out.valuation.relative_value_pct, Some(d("100")));
    assert!(
        out.quality_flags
            .contains(&QualityFlagKey::RelativeValueHigh),
        "the flag is ≥ 100 — exactly 100 fires: {:?}",
        out.quality_flags
    );
    assert_eq!(
        out.verdict_facts.relative_value_below_ceiling,
        CriterionFact::Unmet,
        "the criterion is < 100 — exactly 100 is a measured miss, not insufficiency"
    );
}

#[test]
fn boundary_roe_low_is_strict_below_10() {
    let observations = tutorial_observations();
    // ROE exactly 10 in the latest year: 1.4641 ÷ ((13.31 + 15.972) / 2) = 1.4641 ÷ 14.641.
    let roe_10 = canonical(vec![
        full_year(
            2021, "1000", "1.00", "20.00", "10.00", "0.30", "120", "10.00",
        ),
        full_year(
            2022, "1100", "1.10", "22.00", "11.00", "0.33", "121", "11.00",
        ),
        full_year(
            2023, "1210", "1.21", "24.20", "12.10", "0.363", "121", "12.10",
        ),
        full_year(
            2024, "1331", "1.331", "26.62", "13.31", "0.3993", "119.79", "13.31",
        ),
        full_year(
            2025, "1464.1", "1.4641", "29.282", "14.641", "0.43923", "117.128", "15.972",
        ),
    ]);
    let out = compute(&roe_10, &tutorial_judgment(), &observations);
    assert_eq!(out.management.latest_roe_pct, Some(d("10")));
    assert!(
        !out.quality_flags.contains(&QualityFlagKey::RoeLow),
        "< 10 is strict — exactly 10 is not low: {:?}",
        out.quality_flags
    );
}

#[test]
fn boundary_appreciation_criterion_is_ge_100() {
    let financials = tutorial_financials();
    let mut observations = tutorial_observations();
    // forecast high 44.78976; appreciation exactly 100% needs current = high/2 = 22.39488.
    observations.current_price = Some(d("22.39488"));
    let out = compute(&financials, &tutorial_judgment(), &observations);
    assert_eq!(out.returns.projected_appreciation_pct, Some(d("100")));
    assert_eq!(
        out.verdict_facts.appreciation_at_or_above_double,
        CriterionFact::Met,
        "≥ 100 includes exactly 100 (recorded interpretation of 'roughly doubling')"
    );
}

// ── Confidence & smaller windows (FR8) ──

#[test]
fn low_confidence_still_computes_on_available_data() {
    // Only 3 usable years — below USABLE_YEARS_FLOOR.
    let years = vec![
        full_year(
            2023, "1210", "1.21", "24.20", "12.10", "0.363", "121", "6.05",
        ),
        full_year(
            2024, "1331", "1.331", "26.62", "13.31", "0.3993", "119.79", "6.655",
        ),
        full_year(
            2025, "1464.1", "1.4641", "29.282", "14.641", "0.43923", "117.128", "7.3205",
        ),
    ];
    let out = compute(
        &canonical(years),
        &tutorial_judgment(),
        &tutorial_observations(),
    );
    assert!(out.low_confidence, "3 usable years < 5");
    assert_eq!(
        out.valuation.avg_high_pe,
        Some(d("20")),
        "averages still run on 3 years"
    );
    assert_close(
        out.management.avg_roe_pct,
        "20.95238095238095238095238095",
        "0.000000000000000001",
        "the two years with a year before",
    );
    assert_eq!(
        out.management.roe_avg_years, 2,
        "two years averaged (the first has no year before), never « 5 ans »"
    );
    assert_close(
        out.growth.sales_cagr_pct,
        "10",
        "0.00000000000000000001",
        "2-year-span CAGR",
    );
}

/// Quarterly degenerate inputs: year-ago ≤ 0 or absent ⇒ unknown (recorded interpretation).
#[test]
fn quarterly_changes_with_nonpositive_year_ago_are_unknown() {
    let mut observations = tutorial_observations();
    observations.year_ago_quarter_sales = Some(d("0"));
    observations.year_ago_quarter_eps = None;
    let out = compute(&tutorial_financials(), &tutorial_judgment(), &observations);
    assert_eq!(out.growth.quarterly_sales_change_pct, None);
    assert_eq!(out.growth.quarterly_eps_change_pct, None);
}

/// Determinism smoke check at the explicit level (the property version lives in
/// `ssg_metamorphic.rs`).
#[test]
fn identical_inputs_produce_identical_outputs() {
    let financials = tutorial_financials();
    let judgment = tutorial_judgment();
    let observations = tutorial_observations();
    assert_eq!(
        compute(&financials, &judgment, &observations),
        compute(&financials, &judgment, &observations)
    );
}

/// 2026-07-12: the « plus bas sévère récent » UI entry proposal = the LOWEST low price over the
/// SAME last-5-usable-years window §3 averages over — an older, out-of-window low does not count
/// (the proposal must stay « récent »), and no usable year ⇒ `None` (no proposal, never 0).
#[test]
fn recent_severe_low_proposal_is_the_window_minimum() {
    use steadyinvest_core::ssg::recent_severe_low_proposal;
    // 6 usable years: the OLDEST (2020, low 5) falls OUT of the 5-year window; the window's
    // lows are 10/11/9/12/13 → the proposal is 9, not 5.
    let fin = canonical(vec![
        full_year(2020, "1000", "1.00", "20.00", "5.00", "0.30", "120", "5.00"),
        full_year(
            2021, "1000", "1.00", "20.00", "10.00", "0.30", "120", "5.00",
        ),
        full_year(
            2022, "1000", "1.00", "20.00", "11.00", "0.30", "120", "5.00",
        ),
        full_year(2023, "1000", "1.00", "20.00", "9.00", "0.30", "120", "5.00"),
        full_year(
            2024, "1000", "1.00", "20.00", "12.00", "0.30", "120", "5.00",
        ),
        full_year(
            2025, "1000", "1.00", "20.00", "13.00", "0.30", "120", "5.00",
        ),
    ]);
    assert_eq!(recent_severe_low_proposal(&fin.years), Some(d("9.00")));

    // A shorter usable history still proposes (window shrinks, FR8)…
    let two = canonical(vec![
        full_year(
            2024, "1000", "1.00", "20.00", "12.00", "0.30", "120", "5.00",
        ),
        full_year(
            2025, "1000", "1.00", "20.00", "13.00", "0.30", "120", "5.00",
        ),
    ]);
    assert_eq!(recent_severe_low_proposal(&two.years), Some(d("12.00")));

    // …and an unusable-only history proposes nothing (low prices present but sales absent ⇒
    // the year is not usable ⇒ no window, `None` — never a number from unusable data).
    let mut bare = RawYear::empty(2025);
    bare.low_price = amt("7.00");
    let unusable = canonical(vec![bare]);
    assert_eq!(recent_severe_low_proposal(&unusable.years), None);
}

/// Second review of #365 (lead decision 2026-12-22) — the latest fiscal year as the start skips
/// the years the member left out of the lines, and says which: 2025 left out, the start is 2024's
/// 1.331, grown six years to the horizon 2030: 1.331 × 1.1^6 = 2.357947691.
#[test]
fn the_latest_fiscal_year_start_skips_the_years_left_out() {
    let mut judgment = tutorial_judgment();
    judgment.estimated_high_eps = None;
    judgment.projection_start = ProjectionStart::LatestFiscalYear;
    judgment.excluded_years = vec![2025];
    let out = compute(&tutorial_financials(), &judgment, &tutorial_observations());
    let start = out.growth.eps_start.as_ref().unwrap();
    assert_eq!(
        (start.basis, start.value, start.year, start.left_out.clone()),
        (
            ProjectionStart::LatestFiscalYear,
            d("1.331"),
            2024,
            vec![2025]
        )
    );
    assert_eq!(out.growth.estimated_high_eps, Some(d("2.357947691")));
    let sales = out.growth.sales_start.as_ref().unwrap();
    assert_eq!((sales.value, sales.year), (d("1331"), 2024));
    assert_eq!(sales.left_out, vec![2025]);
    // A year left out before the latest changes nothing of the start.
    judgment.excluded_years = vec![2023];
    let out = compute(&tutorial_financials(), &judgment, &tutorial_observations());
    let start = out.growth.eps_start.as_ref().unwrap();
    assert_eq!((start.value, start.year), (d("1.4641"), 2025));
    assert!(start.left_out.is_empty());
    // The trailing twelve months, current, keep the latest usable year.
    judgment.projection_start = ProjectionStart::TrailingTwelveMonths;
    judgment.excluded_years = vec![2025];
    let out = compute(&tutorial_financials(), &judgment, &tutorial_observations());
    let start = out.growth.eps_start.as_ref().unwrap();
    assert_eq!((start.value, start.year), (d("1.60"), 2025));
}
