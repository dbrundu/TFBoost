//! SVG plots. The geometry is in `domain::plot`; this draws it and adds the
//! crosshair. No inline styles, which the Content Security Policy forbids.

use domain::histogram::Histogram;
use domain::number::si;
use domain::plot::{Axis, bounds, column_path, line_path, nearest, padded, split_title};
use domain::views::Panel;
use leptos::ev::{KeyboardEvent, PointerEvent};
use leptos::html::Div;
use leptos::prelude::*;

const LEFT: f64 = 58.0;
const RIGHT: f64 = 14.0;
const TOP: f64 = 10.0;
const BOTTOM: f64 = 40.0;

/// The width of the plot's box in pixels, so text keeps its size.
fn measured_width(element: NodeRef<Div>, before: f64) -> RwSignal<f64> {
    let width = RwSignal::new(before);
    let measure = move || {
        if let Some(el) = element.try_get_untracked().flatten() {
            let now = el.get_bounding_client_rect().width();
            if now > 0.0 {
                width.set(now.max(240.0));
            }
        }
    };
    Effect::new(move |_| {
        element.track();
        request_animation_frame(measure);
        let handle = window_event_listener(leptos::ev::resize, move |_| measure());
        on_cleanup(move || handle.remove());
    });
    width
}

/// Where the pointer is, in the plot's pixels.
fn pointer_x(element: NodeRef<Div>, ev: &PointerEvent) -> Option<f64> {
    let el = element.get_untracked()?;
    Some(f64::from(ev.client_x()) - el.get_bounding_client_rect().left())
}

/// Gridlines, tick labels and titles.
fn frame(x: &Axis, y: &Axis, width: f64, height: f64) -> impl IntoView + use<> {
    let base = height - BOTTOM;
    let y_ticks = y
        .ticks
        .iter()
        .map(|(value, label)| {
            let at = y.px(*value);
            view! {
                <line class="grid" x1=LEFT x2=width - RIGHT y1=at y2=at />
                <text class="tick" x=LEFT - 8.0 y=at + 4.0 text-anchor="end">{label.clone()}</text>
            }
        })
        .collect_view();
    let x_ticks = x
        .ticks
        .iter()
        .map(|(value, label)| {
            view! { <text class="tick" x=x.px(*value) y=base + 16.0 text-anchor="middle">{label.clone()}</text> }
        })
        .collect_view();
    let middle = TOP + (base - TOP) / 2.0;
    view! {
        {y_ticks}
        <line class="axis" x1=LEFT x2=width - RIGHT y1=base y2=base />
        {x_ticks}
        <text class="tick" x=LEFT + (width - LEFT - RIGHT) / 2.0 y=height - 6.0 text-anchor="middle">{x.title.clone()}</text>
        <text class="tick" x=12 y=middle text-anchor="middle" transform=format!("rotate(-90 12 {middle})")>{y.title.clone()}</text>
    }
}

/// A small box next to `x` with a heading and one line per series.
fn tooltip(
    x: f64,
    width: f64,
    heading: String,
    lines: Vec<(Option<usize>, String)>,
) -> impl IntoView {
    const WIDTH: f64 = 172.0;
    let left = if x + 12.0 + WIDTH > width {
        (x - 12.0 - WIDTH).max(0.0)
    } else {
        x + 12.0
    };
    let height = 28.0 + 18.0 * lines.len() as f64;
    let lines = lines
        .into_iter()
        .enumerate()
        .map(|(i, (series, text))| {
            let y = 38.0 + 18.0 * i as f64;
            view! {
                {series.map(|s| view! { <line class=format!("series s{s}") x1=10 x2=22 y1=y - 4.0 y2=y - 4.0 /> })}
                <text x=if series.is_some() { 28 } else { 10 } y=y>{text}</text>
            }
        })
        .collect_view();
    view! {
        <g class="tooltip" transform=format!("translate({left:.1} {})", TOP + 2.0)>
            <rect width=WIDTH height=height rx="6" />
            <text class="muted" x="10" y="20">{heading}</text>
            {lines}
        </g>
    }
}

/// Signals over time.
#[component]
pub fn LinePlot(panel: Panel) -> impl IntoView {
    const HEIGHT: f64 = 240.0;
    let element = NodeRef::<Div>::new();
    let width = measured_width(element, 720.0);
    let title = panel.title.clone();
    // Two curves on top of each other: the first is a wide, pale line.
    let pair = panel.series.len() > 1;
    let legend = pair.then(|| {
        panel
            .series
            .iter()
            .enumerate()
            .map(|(i, s)| {
                view! {
                    <li>
                        <svg width="18" height="8" aria-hidden="true">
                            <line class=format!("series s{i}") class:under=i == 0 x1="0" x2="18" y1="4" y2="4" />
                        </svg>
                        {s.name.clone()}
                    </li>
                }
            })
            .collect_view()
    });
    let panel = StoredValue::new(panel);
    let axes = Memo::new(move |_| {
        let width = width.get();
        panel.with_value(|p| {
            let (x, y) = bounds(p.series.iter().flat_map(|s| &s.points));
            let columns = (width / 90.0) as usize;
            (
                Axis::new("Time", "s", x, (LEFT, width - RIGHT), columns),
                Axis::new(&p.y_name, &p.y_unit, padded(y), (HEIGHT - BOTTOM, TOP), 4),
            )
        })
    });
    // The crosshair's position in pixels.
    let cursor = RwSignal::new(None::<f64>);
    let on_key = move |ev: KeyboardEvent| {
        let step = match ev.key().as_str() {
            "ArrowLeft" => -8.0,
            "ArrowRight" => 8.0,
            "Escape" => return cursor.set(None),
            _ => return,
        };
        ev.prevent_default();
        cursor.update(|c| *c = Some(c.unwrap_or(width.get_untracked() / 2.0) + step));
    };
    let curves = move || {
        axes.with(|(x, y)| {
            panel.with_value(|p| {
                p.series
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        view! {
                            <path class=format!("series s{i}") class:under=pair && i == 0 d=line_path(&s.points, x, y) />
                        }
                    })
                    .collect_view()
            })
        })
    };
    let crosshair = move || {
        let at = cursor.get()?.clamp(LEFT, width.get() - RIGHT);
        axes.with(|(x, y)| {
            panel.with_value(|p| {
                let time = x.value(at);
                let marks: Vec<_> = p
                    .series
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| Some((i, s.points[nearest(&s.points, time)?])))
                    .collect();
                let (_, first) = *marks.first()?;
                let line = x.px(first.0);
                let dots = marks
                    .iter()
                    .map(|(i, p)| view! { <circle class=format!("dot s{i}") cx=x.px(p.0) cy=y.px(p.1) r="4" /> })
                    .collect_view();
                let lines = marks
                    .iter()
                    .map(|(i, m)| {
                        let value = if p.y_unit.is_empty() { format!("{:.3e}", m.1) } else { si(m.1, &p.y_unit) };
                        if pair { (Some(*i), format!("{} {value}", p.series[*i].name)) } else { (None, value) }
                    })
                    .collect();
                Some(view! {
                    <line class="crosshair" x1=line x2=line y1=TOP y2=HEIGHT - BOTTOM />
                    {dots}
                    {tooltip(line, width.get(), si(first.0, "s"), lines)}
                })
            })
        })
    };
    view! {
        <figure>
            <figcaption><h3>{title.clone()}</h3>{legend.map(|l| view! { <ul class="legend">{l}</ul> })}</figcaption>
            <div class="plot" node_ref=element>
                <svg
                    viewBox=move || format!("0 0 {} {HEIGHT}", width.get())
                    height=HEIGHT
                    role="img"
                    aria-label=title
                    tabindex="0"
                    on:pointermove=move |ev| cursor.set(pointer_x(element, &ev))
                    on:pointerleave=move |_| cursor.set(None)
                    on:blur=move |_| cursor.set(None)
                    on:keydown=on_key
                >
                    {move || axes.with(|(x, y)| frame(x, y, width.get(), HEIGHT))}
                    {curves}
                    {crosshair}
                </svg>
            </div>
        </figure>
    }
}

/// How a measured quantity is written, from the axis title of its histogram.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quantity {
    name: String,
    unit: String,
}

impl Quantity {
    pub fn of(x_title: &str) -> Self {
        let (name, unit) = split_title(x_title);
        Self {
            name: name.to_owned(),
            unit: unit.replace('u', "µ"),
        }
    }

    /// A unit such as µV/ps has its prefix already.
    fn takes_prefix(&self) -> bool {
        !self.unit.contains('/')
    }

    pub fn text(&self, value: f64) -> String {
        if self.takes_prefix() {
            return si(value, &self.unit);
        }
        let digits = (2 - value.abs().max(1e-12).log10().floor() as i32).clamp(0, 6) as usize;
        format!("{value:.digits$} {}", self.unit)
    }

    fn axis(&self, range: (f64, f64), pixels: (f64, f64), ticks: usize) -> Axis {
        if self.takes_prefix() {
            Axis::new(&self.name, &self.unit, range, pixels, ticks)
        } else {
            Axis::new(
                &format!("{} ({})", self.name, self.unit),
                "",
                range,
                pixels,
                ticks,
            )
        }
    }
}

/// The distribution of one measurement.
#[component]
pub fn BarPlot(#[prop(into)] title: String, histogram: Histogram) -> impl IntoView {
    const HEIGHT: f64 = 190.0;
    let element = NodeRef::<Div>::new();
    let width = measured_width(element, 340.0);
    let quantity = StoredValue::new(Quantity::of(&histogram.x_title));
    let step = (histogram.max - histogram.min) / histogram.bins.len().max(1) as f64;
    let top = histogram.bins.iter().copied().fold(1.0, f64::max);
    let start = histogram.min;
    let range = (histogram.min, histogram.max);
    let bins = StoredValue::new(histogram.bins);
    let axes = Memo::new(move |_| {
        let width = width.get();
        (
            quantity.with_value(|q| q.axis(range, (LEFT, width - RIGHT), 4)),
            // Whole numbers only: a tick at half an event means nothing.
            Axis::new(
                "Events",
                "",
                (0.0, top),
                (HEIGHT - BOTTOM, TOP),
                (top as usize).clamp(1, 4),
            ),
        )
    });
    let hovered = RwSignal::new(None::<usize>);
    let on_move = move |ev| {
        let bin = pointer_x(element, &ev).and_then(|px| {
            let bin = ((axes.with_untracked(|(x, _)| x.value(px)) - start) / step).floor();
            let count = bins.with_value(Vec::len);
            (bin >= 0.0 && (bin as usize) < count).then_some(bin as usize)
        });
        hovered.set(bin);
    };
    let edges = move |i: usize| (start + i as f64 * step, start + (i + 1) as f64 * step);
    let bars = move || {
        axes.with(|(x, y)| {
            bins.with_value(|bins| {
                bins.iter()
                    .enumerate()
                    .filter(|(_, n)| **n > 0.0)
                    .map(|(i, n)| {
                        let (left, right) = edges(i);
                        let (left, right) = (x.px(left), x.px(right));
                        // A gap between bars, unless they are thin already.
                        let gap = if right - left > 6.0 { 1.0 } else { 0.25 };
                        view! {
                            <path
                                class="bar"
                                class:hovered=move || hovered.get() == Some(i)
                                d=column_path(left + gap, right - gap, y.px(*n), y.px(0.0))
                            />
                        }
                    })
                    .collect_view()
            })
        })
    };
    let tip = move || {
        let bin = hovered.get()?;
        let count = bins.with_value(|b| b.get(bin).copied())?;
        let (left, right) = edges(bin);
        let (from, to) = quantity.with_value(|q| (q.text(left), q.text(right)));
        let at = axes.with(|(x, _)| x.px((left + right) / 2.0));
        let events = if count == 1.0 {
            "1 event".to_owned()
        } else {
            format!("{count} events")
        };
        Some(tooltip(
            at,
            width.get(),
            format!("{from} – {to}"),
            vec![(None, events)],
        ))
    };
    view! {
        <div class="plot" node_ref=element>
            <svg
                viewBox=move || format!("0 0 {} {HEIGHT}", width.get())
                height=HEIGHT
                role="img"
                aria-label=format!("Histogram: {title}")
                on:pointermove=on_move
                on:pointerleave=move |_| hovered.set(None)
            >
                {move || axes.with(|(x, y)| frame(x, y, width.get(), HEIGHT))}
                {bars}
                {tip}
            </svg>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantities_read_well() {
        let time = Quantity::of("Time (s)");
        assert_eq!(time.text(1.234e-9), "1.23 ns");
        let slope = Quantity::of("Slope (uV/ps)");
        assert_eq!(slope.text(123.4), "123 µV/ps");
        assert_eq!(slope.text(0.01234), "0.0123 µV/ps");
        assert_eq!(slope.text(0.0), "0.000000 µV/ps");
    }
}
