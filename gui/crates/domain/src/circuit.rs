//! The readouts (transfer functions) TFBoost knows, with their parameters.
//!
//! Keys, IDs and formulas follow `tfboost/functions/*.h` and
//! `tfboost/transforms/ConvolutionModule.h`. Default values are those of the
//! previous GUI, or of `examples/config.cfg` for the two it didn't offer.

use serde::{Deserialize, Serialize};

use crate::number::si;

/// What turns the input signal into the output signal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readout {
    #[default]
    DualStage,
    SingleStage,
    ChargeAmplifier,
    DualStageGm,
    IdealIntegrator,
    FromFile,
    /// No convolution: the measurements run on the input signals themselves.
    None,
}

/// One circuit parameter.
#[derive(Debug, PartialEq)]
pub struct Param {
    /// The key in the `.cfg` block.
    pub key: &'static str,
    /// The symbol in the circuit diagram, as (base, subscript).
    pub symbol: (&'static str, &'static str),
    pub label: &'static str,
    pub unit: &'static str,
    pub default: &'static str,
}

const fn p(
    key: &'static str,
    symbol: (&'static str, &'static str),
    label: &'static str,
    unit: &'static str,
    default: &'static str,
) -> Param {
    Param {
        key,
        symbol,
        label,
        unit,
        default,
    }
}

static SINGLE: [Param; 7] = [
    p("Rp", ("r", "π"), "Input resistance", "Ω", "220"),
    p("Rf", ("R", "f"), "Feedback resistance", "Ω", "4300"),
    p("Rl", ("R", "C"), "Load resistance", "Ω", "50"),
    p("gm", ("g", "m"), "Transconductance", "S", "0.5"),
    p("ci", ("C", "in"), "Input capacitance", "F", "2e-12"),
    p("cf", ("C", "f"), "Feedback capacitance", "F", "50e-15"),
    p("co", ("C", "L"), "Load capacitance", "F", "4e-12"),
];

static DUAL: [Param; 9] = [
    p("Rp", ("r", "π"), "Input resistance", "Ω", "220"),
    p("Rf", ("R", "f"), "Feedback resistance", "Ω", "4300"),
    p("Rl", ("R", "C"), "Load resistance", "Ω", "50"),
    p("gm1", ("g", "m"), "Transconductance", "S", "0.5"),
    p("ci", ("C", "in"), "Input capacitance", "F", "2e-12"),
    p("cf", ("C", "f"), "Feedback capacitance", "F", "50e-15"),
    p("co", ("C", "L"), "Load capacitance", "F", "4e-12"),
    p("Gain", ("G", "0"), "Second-stage gain", "", "10"),
    p(
        "tau2",
        ("τ", "*"),
        "Second-stage time constant",
        "s",
        "150e-12",
    ),
];

static MOS: [Param; 6] = [
    p("Rf", ("R", "f"), "Feedback resistance", "Ω", "3e6"),
    p("Rl", ("R", "C"), "Load resistance", "Ω", "570e3"),
    p("gm", ("g", "m"), "Transconductance", "S", "55e-6"),
    p("ci", ("C", "in"), "Input capacitance", "F", "100e-15"),
    p("cf", ("C", "f"), "Feedback capacitance", "F", "5e-15"),
    p("co", ("C", "L"), "Load capacitance", "F", "21e-15"),
];

static DUAL_GM: [Param; 11] = [
    p("Rp", ("r", "π"), "Input resistance", "Ω", "300"),
    p(
        "Rf",
        ("R", "f"),
        "Feedback resistance, stage 1",
        "Ω",
        "3000",
    ),
    p("Rl", ("R", "C"), "Load resistance, stage 1", "Ω", "25"),
    p("gm1", ("g", "m"), "Transconductance, stage 1", "S", "0.8"),
    p(
        "Rf2",
        ("R", "f2"),
        "Feedback resistance, stage 2",
        "Ω",
        "4000",
    ),
    p("Rl2", ("R", "C2"), "Load resistance, stage 2", "Ω", "25"),
    p("gm2", ("g", "m2"), "Transconductance, stage 2", "S", "0.7"),
    p("ci", ("C", "in"), "Input capacitance", "F", "1.5e-12"),
    p("cf", ("C", "f"), "Feedback capacitance", "F", "60e-15"),
    p(
        "co",
        ("C", "L"),
        "Load capacitance, stage 1",
        "F",
        "1.5e-12",
    ),
    p(
        "co2",
        ("C", "L2"),
        "Load capacitance, stage 2",
        "F",
        "1.8e-12",
    ),
];

static IDEAL: [Param; 4] = [
    p("z0", ("Z", "0"), "Gain", "Ω", "110e3"),
    p("tau1", ("τ", "1"), "First pole", "s", "7.74e-9"),
    p("tau2", ("τ", "2"), "Second pole", "s", "18.81e-9"),
    p("tauz", ("τ", "z"), "Zero", "s", "12.66e-9"),
];

impl Readout {
    pub const ALL: [Self; 7] = [
        Self::SingleStage,
        Self::DualStage,
        Self::ChargeAmplifier,
        Self::DualStageGm,
        Self::IdealIntegrator,
        Self::FromFile,
        Self::None,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SingleStage => "Single-stage TIA",
            Self::DualStage => "Dual-stage TIA",
            Self::ChargeAmplifier => "Charge-sensitive amplifier",
            Self::DualStageGm => "Dual-stage TIA, full model",
            Self::IdealIntegrator => "Ideal integrator",
            Self::FromFile => "From file",
            Self::None => "None: measure the input",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::SingleStage => {
                "Single-stage transimpedance amplifier with a bipolar transistor. The program always uses the critically damped response."
            }
            Self::DualStage => {
                "A single-stage bipolar TIA followed by a single-pole voltage gain. The program always uses the critically damped response."
            }
            Self::ChargeAmplifier => {
                "Single-stage MOS charge-sensitive amplifier. Every damping behaviour is modelled."
            }
            Self::DualStageGm => {
                "Two bipolar stages, each with its own feedback, load and transconductance."
            }
            Self::IdealIntegrator => "An integrator described by its gain, two poles and one zero.",
            Self::FromFile => {
                "A transfer function tabulated in a file: time and response, separated by spaces. The Deconvolution page makes one from a measured input and output."
            }
            Self::None => {
                "No convolution: the timing and amplitude measurements run directly on the input signals."
            }
        }
    }

    /// The name of the `.cfg` block and of the `TransferFunction` key. Without
    /// a convolution the program still reads one block, for the sampling and
    /// the thresholds.
    pub fn block(self) -> &'static str {
        match self {
            Self::SingleStage | Self::None => "TIA_BJT_1stage",
            Self::DualStage => "TIA_BJT_2stages",
            Self::ChargeAmplifier => "TIA_MOS",
            Self::DualStageGm => "TIA_BJT_2stages_GM",
            Self::IdealIntegrator => "TIA_IdealInt",
            Self::FromFile => "FromFile",
        }
    }

    /// Must match the table in `ConfigParser.h`, or the program refuses to run.
    pub fn id(self) -> i64 {
        match self {
            Self::ChargeAmplifier => 0,
            Self::DualStage => 1,
            Self::DualStageGm => 2,
            Self::SingleStage | Self::None => 3,
            Self::IdealIntegrator => 4,
            Self::FromFile => 5,
        }
    }

    pub fn params(self) -> &'static [Param] {
        match self {
            Self::SingleStage => &SINGLE,
            Self::DualStage => &DUAL,
            Self::ChargeAmplifier => &MOS,
            Self::DualStageGm => &DUAL_GM,
            Self::IdealIntegrator => &IDEAL,
            Self::FromFile | Self::None => &[],
        }
    }

    pub fn default_samples(self) -> &'static str {
        match self {
            Self::ChargeAmplifier => "262144",
            Self::IdealIntegrator => "131072",
            _ => "16384",
        }
    }

    pub fn default_arc_delay(self) -> &'static str {
        match self {
            Self::ChargeAmplifier => "5e-9",
            _ => "200e-12",
        }
    }

    /// The end of the time axis of TFBoost's own summary plot, in seconds.
    pub fn plot_range(self) -> f64 {
        match self {
            Self::ChargeAmplifier | Self::IdealIntegrator => 50e-9,
            Self::FromFile => 10e-9,
            _ => 4e-9,
        }
    }

    /// The circuit diagram, as a file under `/img`.
    pub fn diagram(self) -> Option<&'static str> {
        match self {
            Self::SingleStage | Self::DualStage => Some("singlestage.png"),
            Self::ChargeAmplifier => Some("csastage.png"),
            _ => None,
        }
    }
}

/// A quantity computed from the circuit parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derived {
    pub label: &'static str,
    pub value: String,
}

/// What the parameters amount to: gain, time constant and damping, with the
/// formulas of the C++ transfer functions. Empty when the readout has none or
/// when the values make no physical sense.
pub fn derived(readout: Readout, param: impl Fn(&str) -> Option<f64>) -> Vec<Derived> {
    compute(readout, param).unwrap_or_default()
}

fn compute(readout: Readout, param: impl Fn(&str) -> Option<f64>) -> Option<Vec<Derived>> {
    let row = |label, value: f64, unit| Derived {
        label,
        value: si(value, unit),
    };
    let rows = match readout {
        Readout::SingleStage | Readout::DualStage => {
            let gm = param("gm").or_else(|| param("gm1"))?;
            let (rp, rf, rl) = (param("Rp")?, param("Rf")?, param("Rl")?);
            let (ci, cf, co) = (param("ci")?, param("cf")?, param("co")?);
            let xi = ci * co + co * cf + cf * ci;
            let d = rp * (1.0 + gm * rl) + rl + rf;
            let gain = (rp * gm * rl * rf - rp) / d;
            let tau = (rf * rl * rp * xi / d).sqrt();
            let zeta = 0.5
                * (rp * ci * (rf + rl)
                    + rf * cf * (rp * (1.0 + gm * rl) + rl)
                    + rl * co * (rf + rp))
                / (d * rf * rl * rp * xi).sqrt();
            let mut rows = vec![row("Transimpedance, Rm0", gain, "Ω")];
            if readout == Readout::DualStage {
                rows.push(row(
                    "With the second stage, G0·Rm0",
                    gain * param("Gain")?,
                    "Ω",
                ));
            }
            rows.push(row("Time constant, τ", tau, "s"));
            rows.push(Derived {
                label: "Damping, ζ",
                value: format!("{zeta:.2}"),
            });
            (tau.is_finite() && zeta.is_finite()).then_some(rows)?
        }
        Readout::ChargeAmplifier => {
            let (rf, rl, gm) = (param("Rf")?, param("Rl")?, param("gm")?);
            let (ci, cf, co) = (param("ci")?, param("cf")?, param("co")?);
            let xi = ci * co + co * cf + cf * ci;
            let ro = rf * rl / (rf + rl);
            let g0 = gm * ro - ro / rf;
            let tau = (rf * ro * xi / (1.0 + g0)).sqrt();
            let zeta =
                0.5 * (rf * (ci + cf * (1.0 + g0)) + ro * co) / ((1.0 + g0) * ro * rf * xi).sqrt();
            // The limits at which TIA_MOS.h switches formula.
            let damping = match zeta {
                z if z > 1.05 => "overdamped",
                z if z > 0.95 => "critically damped",
                _ => "underdamped",
            };
            let rows = vec![
                row("Transimpedance, Rm0", rf * g0 / (1.0 + g0), "Ω"),
                row("Time constant, τ", tau, "s"),
                Derived {
                    label: "Damping, ζ",
                    value: format!("{zeta:.2}, {damping}"),
                },
            ];
            (tau.is_finite() && zeta.is_finite()).then_some(rows)?
        }
        _ => return None,
    };
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::number::parse_float;

    fn defaults(readout: Readout) -> impl Fn(&str) -> Option<f64> {
        move |key| {
            readout
                .params()
                .iter()
                .find(|p| p.key == key)
                .and_then(|p| parse_float(p.default))
        }
    }

    #[test]
    fn every_default_is_a_number() {
        for readout in Readout::ALL {
            for param in readout.params() {
                assert!(
                    parse_float(param.default).is_some(),
                    "{readout:?} {}",
                    param.key
                );
            }
        }
    }

    #[test]
    fn single_stage_numbers() {
        let rows = derived(Readout::SingleStage, defaults(Readout::SingleStage));
        // Rm0 = (220·0.5·50·4300 − 220) / (220·26 + 50 + 4300) = 2348.5 Ω
        assert_eq!(rows[0].value, "2.35 kΩ");
        // τ = sqrt(4300·50·220·8.3e-24 / 10070)
        assert_eq!(rows[1].value, "197 ps");
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn dual_stage_multiplies_by_the_gain() {
        let rows = derived(Readout::DualStage, defaults(Readout::DualStage));
        assert_eq!(rows[1].value, "23.5 kΩ");
    }

    #[test]
    fn charge_amplifier_reports_damping() {
        let rows = derived(Readout::ChargeAmplifier, defaults(Readout::ChargeAmplifier));
        assert!(rows[2].value.contains("damped"), "{:?}", rows[2]);
    }

    #[test]
    fn nonsense_gives_nothing() {
        assert!(derived(Readout::SingleStage, |_| Some(0.0)).is_empty());
        assert!(derived(Readout::SingleStage, |_| None).is_empty());
        assert!(derived(Readout::FromFile, |_| Some(1.0)).is_empty());
    }
}
