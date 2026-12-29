//! ShockGlass transition geometry. All inputs are in DIPs except for the
//! physical viewport. Morph must stay byte-compatible with MorphParams in HLSL.
use super::{Rect, lerp, rect, smooth};

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Morph {
    reach: Rect,
    root: Rect,
    popup: Rect,
    drop: Rect,
    root_radius: f32,
    popup_radius: f32,
    drop_radius: f32,
    bridge: f32,
    glow: [f32; 4],
    fill: f32,
    reveal: f32,
    heat: f32,
    settle: f32,
    scale: f32,
    pad: [f32; 3],
    kept: Rect,
}
const _: () =
    assert!(std::mem::size_of::<Morph>() == 144 && std::mem::offset_of!(Morph, kept) == 128);
impl Morph {
    // The drawer is already laid out at its visible position. Keep its size
    // and the title bar fixed while ShockGlass refracts the sliding edge.
    pub(super) fn sidebar(b: Rect, dpi: f32, viewport: Rect, t: f32, power: f32) -> Self {
        let panel = b.scale(dpi);
        let margin = 32. * dpi;
        let reach = rect(panel.x - margin, panel.y, panel.w + 2. * margin, panel.h);
        Self {
            reach: reach.intersect(viewport),
            popup: panel,
            drop: panel,
            fill: 1.,
            reveal: 1.,
            heat: 4. * t * (1. - t) * power,
            scale: dpi,
            kept: viewport,
            ..Self::default()
        }
    }
}

fn expand(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (-6.6 * t).exp() * ((7.4 * t).cos() + 0.6 * (7.4 * t).sin()) * (1. - t * t * t)
}
fn edge(a: f32, b: f32, t: f32) -> f32 {
    lerp(a, b, t.min(1.)) + ((b - a) * (t - 1.).max(0.)).clamp(-12., 12.)
}
pub struct Lens {
    pub from: Rect,
    pub to: Rect,
    pub radius: f32,
    pub t: f32,
    pub power: f32,
    pub home: bool,
}
impl Lens {
    pub fn constants(&self, dpi: f32, viewport: Rect, tint: u32) -> Morph {
        let Self {
            from,
            to,
            radius,
            t,
            power,
            home,
        } = *self;
        let across = from.right() <= to.x;
        let above = from.bottom() <= to.y;
        let along = above && across;
        let seed = from.w.min(from.h).clamp(50., 90.);
        let squeeze = smooth(t / 0.26);
        let rounded = if from.h <= seed {
            smooth(t / 0.136)
        } else {
            squeeze
        };
        let mut sw = lerp(from.w, seed * 1.2, squeeze);
        let mut sh = lerp(from.h, seed, rounded);
        let offset = if along {
            (from.w - sw).max(0.) * 0.5
        } else {
            0.
        };
        let dx = to.cx() - from.cx();
        let dy = to.cy() - from.cy();
        let lead = smooth((t - 0.125) / 0.41);
        let tail = smooth((t - 0.209) / 0.37);
        let pull = |v: f32| v.clamp(-612., 612.) * (lead - tail).max(0.);
        let turn = if across {
            smooth((t - 0.29) / 0.146)
        } else {
            1.
        };
        let sx = pull(dx);
        let sy = pull(dy) * turn;
        let cx = from.cx() + offset * (1. - tail) + dx * tail + sx * 0.5;
        let cy = from.cy() + dy * turn * tail + sy * 0.5;
        sw += sx.abs();
        sh += sy.abs();
        let sweep = rect(cx - sw * 0.5, cy - sh * 0.5, sw, sh);
        let travel = ((t - 0.29) / 0.71).clamp(0., 1.);
        let spread = expand(travel * travel * 1.12 / (travel + 0.12));
        let x = edge(sweep.x, to.x, spread);
        let y = edge(sweep.y, to.y, spread);
        let drop = rect(
            x,
            y,
            edge(sweep.right(), to.right(), spread) - x,
            edge(sweep.bottom(), to.bottom(), spread) - y,
        );
        let release = smooth(t / if along { 0.255 } else { 0.365 });
        let neck = if along {
            smooth((t - 0.145) / 0.11)
        } else {
            smooth((t - 0.196) / 0.153)
        };
        let root = from
            .center(from.w * (1. - release), from.h * (1. - release))
            .offset(
                if across { from.w * 0.25 * release } else { 0. },
                if !across && above {
                    from.h * 0.25 * release
                } else {
                    0.
                },
            );
        let round = (drop.w.min(drop.h) * 0.5).min(90.);
        let base = round.min(9.);
        let settle_radius = smooth((t - 0.64) / 0.28);
        let bulge = smooth(t / 0.135) * (1. - smooth((t - 0.41) / 0.42));
        let bounds = root
            .union(drop)
            .union(to)
            .pad(-64.)
            .scale(dpi)
            .intersect(viewport);
        let reach = rect(
            bounds.x.floor(),
            bounds.y.floor(),
            bounds.right().ceil() - bounds.x.floor(),
            bounds.bottom().ceil() - bounds.y.floor(),
        );
        let component = |n: u32| ((tint >> n) & 255) as f32 / 255.;
        Morph {
            reach,
            root: root.scale(dpi),
            drop: drop.scale(dpi),
            popup: to.scale(dpi),
            root_radius: base * dpi,
            popup_radius: radius * dpi,
            drop_radius: lerp(lerp(base, round, bulge), radius.min(round), settle_radius) * dpi,
            bridge: 24. * dpi * smooth(t / 0.085) * (1. - neck),
            fill: smooth((t - 0.29) / 0.315),
            reveal: if home {
                1.
            } else {
                ((t - 0.31) / 0.286).clamp(0., 1.)
            },
            heat: 0.915 * smooth(t / 0.065) * (1. - smooth((t - 0.44) / 0.41)) * power,
            settle: smooth((t - 0.82) / 0.18),
            glow: [component(16), component(8), component(0), 1.],
            scale: dpi,
            pad: [0.; 3],
            kept: viewport,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Motion {
    start: f64,
    duration: f64,
    begin: f32,
    end: f32,
}
impl Motion {
    pub fn running(self, now: f64) -> bool {
        self.duration > 0. && now < self.start + self.duration
    }
    pub fn at(self, now: f64) -> f32 {
        if self.running(now) {
            lerp(
                self.begin,
                self.end,
                ((now - self.start) / self.duration).clamp(0., 1.) as f32,
            )
        } else {
            self.end
        }
    }
    pub fn direct(&mut self, v: f32) {
        self.begin = v;
        self.end = v;
        self.duration = 0.
    }
    pub fn toward(&mut self, v: f32, now: f64, ms: f64) {
        self.begin = self.at(now);
        self.end = v;
        self.start = now;
        self.duration = (self.end - self.begin).abs() as f64 * ms;
    }
    pub fn open(&mut self, now: f64, ms: f64) {
        self.direct(0.);
        self.toward(1., now, ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversal_and_bounds() {
        let mut m = Motion::default();
        m.open(100., 300.);
        let p = m.at(222.);
        m.toward(0., 222., 300.);
        assert_eq!(p, m.at(222.));
        assert_eq!(m.at(345.), 0.);
        let viewport = rect(0., 0., 1920., 1080.);
        for t in 0..=100 {
            let lens = Lens {
                from: rect(14., 45., 24., 24.),
                to: rect(190., 200., 470., 430.),
                radius: 12.,
                t: t as f32 / 100.,
                power: 1.,
                home: false,
            };
            let v = lens.constants(1.5, viewport, 0xd37918);
            assert!(
                v.reach.right() <= 1920.
                    && v.reach.x >= 0.
                    && v.reach.bottom() <= 1080.
                    && v.reach.y >= 0.
            );
            if t == 100 {
                assert!((v.popup.w - v.drop.w).abs() < 0.1);
                assert_eq!(v.settle, 1.)
            }
        }
    }
}
