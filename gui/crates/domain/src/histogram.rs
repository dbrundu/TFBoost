//! Histograms from the ROOT macros (`plots/*.C`) TFBoost saves, so they can
//! be drawn without ROOT.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Histogram {
    pub title: String,
    pub x_title: String,
    pub min: f64,
    pub max: f64,
    /// Bin contents, without underflow and overflow.
    pub bins: Vec<f64>,
    pub entries: f64,
}

impl Histogram {
    /// Reads a macro with one `TH1D`. ROOT 6.38 writes the contents as a
    /// vector, older versions as one `SetBinContent` per bin.
    pub fn parse(macro_text: &str) -> Option<Self> {
        let (_, rest) = macro_text.split_once("new TH1D(")?;
        let (_, rest) = quoted(rest)?;
        let (title, rest) = quoted(rest)?;
        let mut numbers = rest
            .split_once(')')?
            .0
            .split(',')
            .filter_map(|n| n.trim().parse::<f64>().ok());
        let (count, min, max) = (numbers.next()?, numbers.next()?, numbers.next()?);
        if !(1.0..=1e7).contains(&count) {
            return None;
        }
        let count = count as usize;

        // Bin 0 is the underflow and bin count + 1 the overflow.
        let mut all = vec![0.0; count + 2];
        if let Some((_, list)) = rest.split_once("std::vector<Double_t>") {
            let list = list.split_once('{')?.1.split_once('}')?.0;
            for (slot, value) in all.iter_mut().zip(list.split(',')) {
                *slot = value.trim().parse().ok()?;
            }
        } else {
            for call in rest.split("->SetBinContent(").skip(1) {
                let Some((bin, value)) = call
                    .split_once(')')
                    .and_then(|(args, _)| args.split_once(','))
                else {
                    continue;
                };
                if let (Ok(bin), Ok(value)) = (bin.trim().parse::<usize>(), value.trim().parse())
                    && let Some(slot) = all.get_mut(bin)
                {
                    *slot = value;
                }
            }
        }
        let entries = rest
            .split_once("->SetEntries(")
            .and_then(|(_, r)| r.split_once(')'))
            .and_then(|(n, _)| n.trim().parse().ok())
            .unwrap_or_else(|| all.iter().sum());
        let x_title = rest
            .split_once("GetXaxis()->SetTitle(")
            .and_then(|(_, r)| quoted(r))
            .map(|(t, _)| t)
            .unwrap_or_default();
        Some(Self {
            title,
            x_title,
            min,
            max,
            bins: all[1..=count].to_vec(),
            entries,
        })
    }

    fn width(&self) -> f64 {
        (self.max - self.min) / self.bins.len() as f64
    }

    /// Mean and standard deviation from the bin contents, so to within the
    /// bin width. `None` when there is nothing in range.
    pub fn stats(&self) -> Option<(f64, f64)> {
        let total: f64 = self.bins.iter().sum();
        if total <= 0.0 {
            return None;
        }
        let center = |i: usize| self.min + (i as f64 + 0.5) * self.width();
        let moment = |f: &dyn Fn(f64) -> f64| {
            self.bins
                .iter()
                .enumerate()
                .map(|(i, n)| n * f(center(i)))
                .sum::<f64>()
                / total
        };
        let mean = moment(&|x| x);
        Some((mean, moment(&|x| (x - mean).powi(2)).sqrt()))
    }

    /// The part with entries, in at most `max_bars` bars: neighbouring bins
    /// are added up. Jitter histograms, for example, have 2000 bins over 2 ns
    /// with everything in the middle.
    #[must_use]
    pub fn compact(&self, max_bars: usize) -> Self {
        let filled = |n: &f64| *n != 0.0;
        let (Some(first), Some(last)) = (
            self.bins.iter().position(filled),
            self.bins.iter().rposition(filled),
        ) else {
            return self.clone();
        };
        let group = (last - first + 1).div_ceil(max_bars.max(1));
        let bars: Vec<f64> = self.bins[first..=last]
            .chunks(group)
            .map(|c| c.iter().sum())
            .collect();
        let min = self.min + first as f64 * self.width();
        Self {
            max: min + (bars.len() * group) as f64 * self.width(),
            min,
            bins: bars,
            ..self.clone()
        }
    }
}

/// The string literal at the start of `text` and what follows it.
fn quoted(text: &str) -> Option<(String, &str)> {
    let start = text.find('"')? + 1;
    let mut out = String::new();
    let mut escaped = false;
    for (i, c) in text[start..].char_indices() {
        match c {
            _ if escaped => {
                out.push(c);
                escaped = false;
            }
            '\\' => escaped = true,
            '"' => return Some((out, &text[start + i + 1..])),
            c => out.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: &str = r#"
   TH1D *h__2 = new TH1D("histTOA", "Time (LE), \"x\"", 4, 1e-09, 5e-09);
   std::vector<Double_t> h__2_vect1{
      9, 0, 2, 2,
      0, 7
   };
   for (Int_t bin = 0; bin < 6; bin++)
      if (h__2_vect1[bin])
         h__2->SetBinContent(bin, h__2_vect1[bin]);
   h__2->SetEntries(20);
   h__2->GetXaxis()->SetTitle("Time (s)");"#;

    #[test]
    fn reads_the_vector_form() {
        let h = Histogram::parse(NEW).unwrap();
        assert_eq!(h.title, "Time (LE), \"x\"");
        assert_eq!(h.x_title, "Time (s)");
        assert_eq!(h.bins, [0.0, 2.0, 2.0, 0.0]);
        assert_eq!(h.entries, 20.0);
        let (mean, sigma) = h.stats().unwrap();
        assert!((mean - 3e-9).abs() < 1e-18 && (sigma - 0.5e-9).abs() < 1e-18);
    }

    #[test]
    fn reads_the_old_form() {
        let text = r#"TH1D *h = new TH1D("a","b",3,0,3);
   h->SetBinContent(0,5);
   h->SetBinContent(2,4);
   h->SetEntries(9);"#;
        let h = Histogram::parse(text).unwrap();
        assert_eq!(h.bins, [0.0, 4.0, 0.0]);
        assert_eq!(h.entries, 9.0);
    }

    #[test]
    fn ignores_other_plots() {
        assert_eq!(Histogram::parse("new TH2D(\"a\",\"b\",3,0,3,3,0,3);"), None);
        assert_eq!(Histogram::parse("new TH1D(\"a\",\"b\",0,0,3);"), None);
        assert_eq!(Histogram::parse(""), None);
    }

    #[test]
    fn compacts_to_the_filled_part() {
        let mut bins = vec![0.0; 2000];
        bins[1000..1100].fill(1.0);
        let h = Histogram {
            title: String::new(),
            x_title: String::new(),
            min: -1.0,
            max: 1.0,
            bins,
            entries: 100.0,
        };
        let c = h.compact(50);
        assert_eq!(c.bins, vec![2.0; 50]);
        assert!((c.min - 0.0).abs() < 1e-12 && (c.max - 0.1).abs() < 1e-12);
        let empty = Histogram {
            bins: vec![0.0; 3],
            ..h
        };
        assert_eq!(empty.compact(50).bins.len(), 3);
        assert_eq!(empty.stats(), None);
    }
}
